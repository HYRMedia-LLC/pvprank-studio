//! The bans and exceptions of the cup rules: the search, a pasted list and the quick filters.

use rune::{Cursor, El, col, row, spacer};
use rune_kit::{ButtonVariant, Checkbox, ControlSize, Kit};
use studio_formats::league;
use studio_formats::quick_add::{
    GroupState, GroupStatus, NameResult, family_forms, groups, species_forms,
};

use super::rules::{group, open, panel};
use super::*;
use crate::draft::inputs;
use crate::studio::{ListedName, Pokemon, RuleSection, SpeciesList, TOP_RANKS, is_list};

/// A longer list of bans or exceptions shows only its last entries.
const SHORT_LIST: usize = 8;

/// A row under the species search that adds `ids`.
struct Suggestion<'a> {
    key: String,
    name: String,
    form: Option<&'a Pokemon>,
    ids: Vec<String>,
}

fn verb(app: &Studio) -> &'static str {
    match app.species_kind {
        SpeciesList::Bans => "Ban",
        SpeciesList::Exceptions => "Allow",
    }
}

fn pokemon<'a>(app: &'a Studio, id: &str) -> Option<&'a Pokemon> {
    app.pokemon.iter().find(|p| p.id == id)
}

pub(super) fn name_of(app: &Studio, id: &str) -> String {
    pokemon(app, id).map_or_else(|| title(id), |p| p.name.clone())
}

/// The name without the form in parentheses.
fn species_name(name: &str) -> &str {
    name.split(" (").next().unwrap_or(name)
}

/// The form in the parentheses of a name.
fn form_name(name: &str) -> String {
    let form = name.strip_prefix(species_name(name)).unwrap_or_default();
    let form = form.replace(['(', ')'], "");
    if form.trim().is_empty() {
        "Regular".into()
    } else {
        form.trim().into()
    }
}

/// The forms with `text` in the name or the ID, the closest first.
pub(super) fn matching<'a>(app: &'a Studio, text: &str) -> Vec<&'a Pokemon> {
    let query = text.trim().to_lowercase().replace('_', " ");
    if query.is_empty() {
        return vec![];
    }
    let mut matches: Vec<&Pokemon> = app
        .pokemon
        .iter()
        .filter(|p| {
            p.name.to_lowercase().contains(&query) || p.id.replace('_', " ").contains(&query)
        })
        .collect();
    let starts = |p: &Pokemon| p.name.to_lowercase().starts_with(&query);
    matches.sort_by(|a, b| {
        starts(b)
            .cmp(&starts(a))
            .then(a.name.chars().count().cmp(&b.name.chars().count()))
            .then_with(|| {
                a.name
                    .to_lowercase()
                    .cmp(&b.name.to_lowercase())
                    .then(a.name.cmp(&b.name))
            })
    });
    matches
}

fn species_matches<'a>(app: &'a Studio, selected: &[String]) -> Vec<&'a Pokemon> {
    let text = app.species_search.text.trim();
    if text.is_empty() {
        return vec![];
    }
    let mut matches = matching(app, text);
    if matches.is_empty() {
        // Another word order, or a typing error.
        let ids = app.listed.first().map(|name| match &name.result {
            NameResult::Form(id) => std::slice::from_ref(id),
            NameResult::Forms(ids) | NameResult::Similar(ids) => ids,
            NameResult::Unknown => &[],
        });
        matches = ids
            .unwrap_or_default()
            .iter()
            .filter_map(|id| pokemon(app, id))
            .collect();
    }
    matches.retain(|p| !selected.contains(&p.id));
    matches.truncate(5);
    matches
}

/// The forms that match the search, then all forms and the evolution family of the first one.
fn suggestions<'a>(app: &'a Studio, draft: &Draft, selected: &[String]) -> Vec<Suggestion<'a>> {
    let matches = species_matches(app, selected);
    let mut out: Vec<Suggestion> = matches
        .iter()
        .map(|p| Suggestion {
            key: format!("species-add-{}", p.id),
            name: p.name.clone(),
            form: Some(p),
            ids: vec![p.id.clone()],
        })
        .collect();
    let query = app.species_search.text.trim().to_lowercase();
    let Some(first) = matches
        .first()
        .filter(|p| query.chars().count() > 2 && p.name.to_lowercase().starts_with(&query))
    else {
        return out;
    };
    let list = app.species_kind;
    let all = species_forms(draft, list, &first.id).unwrap_or_default();
    let family = family_forms(draft, list, &first.id).unwrap_or_default();
    let name = species_name(&first.name);
    let larger = family.len() > all.len();
    for (key, label, ids, offer) in [
        (
            "species-all-forms",
            format!("{name}, all forms"),
            &all,
            all.len() > 1,
        ),
        (
            "species-family",
            format!("{name}, evolution family"),
            &family,
            larger,
        ),
    ] {
        let missing = list.missing(draft, ids);
        if offer && !missing.is_empty() {
            out.push(Suggestion {
                key: key.into(),
                name: label,
                form: None,
                ids: missing,
            });
        }
    }
    out
}

/// The switch between bans and exceptions, with the length of each list.
fn kind(app: &Studio, k: &Kit, draft: &Draft) -> El {
    let label = |name: &str, list: SpeciesList| match list.of(draft).len() {
        0 => name.to_owned(),
        n => format!("{name}  {n}"),
    };
    let labels = [
        label("Bans", SpeciesList::Bans),
        label("Exceptions", SpeciesList::Exceptions),
    ];
    let control = segmented(
        &[labels[0].as_str(), labels[1].as_str()],
        Some(usize::from(app.species_kind == SpeciesList::Exceptions)),
        "Bans and exceptions",
        |s, i, _| {
            s.species_kind_picked(if i == 0 {
                SpeciesList::Bans
            } else {
                SpeciesList::Exceptions
            })
        },
    )
    .fit()
    .build(k);
    keyed(control, "species-kind")
}

/// One name of a pasted list that needs a choice, or that has no match.
fn unclear_name(app: &Studio, k: &Kit, index: usize, name: &ListedName) -> Option<El> {
    let (hint, ids) = match &name.result {
        NameResult::Form(_) => return None,
        NameResult::Forms(ids) => ("Which form?", ids.as_slice()),
        NameResult::Similar(ids) => ("Did you mean?", ids.as_slice()),
        NameResult::Unknown => ("No match", &[][..]),
    };
    let one_species = matches!(name.result, NameResult::Forms(_));
    let choice = |key: String, label: String, ids: Vec<String>| {
        let on = name.chosen == ids;
        button(k, &key, label.clone())
            .variant(if on {
                ButtonVariant::Submit
            } else {
                ButtonVariant::Outline
            })
            .size(ControlSize::Small)
            .on(move |s, _| s.choose_listed(index, ids.clone()))
            .checked(on)
            .label(format!("{}: {label}", name.text))
    };
    let mut choices: Vec<El> = ids
        .iter()
        .map(|id| {
            let full = name_of(app, id);
            let label = if one_species { form_name(&full) } else { full };
            choice(format!("listed-{index}-{id}"), label, vec![id.clone()])
        })
        .collect();
    if one_species {
        choices.push(choice(
            format!("listed-{index}-all"),
            "All of these".into(),
            ids.to_vec(),
        ));
    }
    let mut out = col()
        .key(format!("listed-{index}"))
        .w_full()
        .gap(6.0)
        .child(
            center().children([
                ts(k, name.text.clone(), 13.0, Some(MEDIUM))
                    .max_lines(2)
                    .min_w(0.0)
                    .shrink(),
                note(k, hint),
            ]),
        );
    if !choices.is_empty() {
        out = out.child(row().w_full().gap(6.0).flex_wrap().children(choices));
    }
    Some(out)
}

/// The names of a pasted list, before the designer adds them.
fn list_review(app: &Studio, k: &Kit) -> El {
    let ready = app.listed_forms();
    let settled = app.settled_forms().len();
    let mut out: Vec<El> = Vec::new();
    if !ready.is_empty() {
        let names: Vec<String> = ready.iter().map(|id| name_of(app, id)).collect();
        out.push(
            note(k, names.join(", "))
                .key("listed-ready")
                .max_lines(6)
                .help(names.join(", ")),
        );
    }
    let plain = app.plain_names();
    if !plain.is_empty() {
        let names: Vec<&str> = plain.iter().map(|i| app.listed[*i].text.as_str()).collect();
        out.push(
            col()
                .key("listed-plain")
                .w_full()
                .gap(6.0)
                .items_start()
                .children([
                    note(k, format!("Regular form only: {}", names.join(", "))).max_lines(4),
                    button(k, "listed-other-forms", "Include other forms")
                        .variant(ButtonVariant::Outline)
                        .size(ControlSize::Small)
                        .on(|s, _| s.include_other_forms()),
                ]),
        );
    }
    if settled > ready.len() {
        let there = match app.species_kind {
            SpeciesList::Bans => "already banned",
            SpeciesList::Exceptions => "already allowed",
        };
        out.push(note(k, format!("{} {there}", settled - ready.len())).key("listed-there"));
    }
    out.extend(
        app.listed
            .iter()
            .enumerate()
            .filter_map(|(i, name)| unclear_name(app, k, i, name)),
    );
    out.push(
        button(
            k,
            "listed-add",
            match ready.len() {
                0 => format!("{} Pokémon", verb(app)),
                n => format!("{} {n} Pokémon", verb(app)),
            },
        )
        .variant(ButtonVariant::Submit)
        .size(ControlSize::Large)
        .disabled(ready.is_empty())
        .on(|s, _| s.add_listed())
        .w_full(),
    );
    col().w_full().gap(12.0).children(out)
}

fn suggestion_row(app: &Studio, k: &Kit, s: &Suggestion, selected: bool) -> El {
    let mut body = vec![ts(k, s.name.clone(), 13.0, Some(MEDIUM)).truncate()];
    body.push(match s.form {
        Some(p) => center().children(p.types.iter().map(|t| type_name(k, t))),
        None => {
            let names: Vec<String> = s.ids.iter().map(|id| name_of(app, id)).collect();
            note(k, names.join(", ")).truncate()
        }
    });
    let ids = s.ids.clone();
    table_row(
        k,
        selected,
        true,
        move |s: &mut Studio, _: &mut Tx| s.add_species(&ids),
        None,
        vec![col().w_full().min_w(0.0).gap(2.0).children(body)],
    )
    .key(s.key.clone())
    .w_full()
    .padding(6.0)
    .radius(6.0)
    .cursor(Cursor::Pointer)
    .label(format!("{} {}", verb(app), s.name))
    .help(s.name.clone())
}

/// The species search. It takes a part of a name, or a list of names.
fn search(app: &Studio, k: &Kit, found: &[Suggestion], index: usize) -> El {
    let help = match app.species_kind {
        SpeciesList::Bans => "A species ban includes its Shadow and XS forms.",
        SpeciesList::Exceptions => {
            "An exception allows the selected form through bans and type filters."
        }
    };
    let mut search = clearable(
        &app.species_search,
        |s| &mut s.species_search,
        Studio::species_searched,
    )
    .large()
    .placeholder("Find or paste Pokémon")
    .on_input_paste(|s: &mut Studio, content, _| s.paste_species(content.text()));
    if is_list(&app.species_search.text) {
        search = search.on_submit(|s: &mut Studio, _| s.add_listed());
    } else if let Some(current) = found.get(index) {
        let ids = current.ids.clone();
        search = search.on_submit(move |s: &mut Studio, _| s.add_species(&ids));
    }
    let total = found.len();
    let has_query = !app.species_search.text.is_empty();
    let search = keyed(search.build(k), "species-search")
        .label("Find or paste Pokémon")
        .help(help);
    let mut field = col().grow(1.0).min_w(0.0).child(search);
    if total > 0 || has_query {
        // The arrow keys move through the matches, and Escape clears the search.
        field = field.on_key_preview(move |s: &mut Studio, ev, tx| {
            if total > 0 && keys("down", ev, tx) {
                s.species_index = (index + 1) % total;
            } else if total > 0 && keys("up", ev, tx) {
                s.species_index = (index + total - 1) % total;
            } else if has_query && !tx.key_repeat() && keys("escape", ev, tx) {
                s.species_search.replace_text("");
                s.species_searched();
            } else {
                return false;
            }
            true
        });
    }
    field
}

pub fn species_editor(v: &V) -> El {
    let (app, k) = (v.app, v.k);
    let draft = inputs(&app.editor);
    let mut chosen: Vec<&String> = Vec::new();
    for id in app.species_kind.of(&draft) {
        if !chosen.contains(&id) {
            chosen.push(id);
        }
    }
    let listing = is_list(&app.species_search.text);
    let found = if listing {
        vec![]
    } else {
        suggestions(app, &draft, app.species_kind.of(&draft))
    };
    let index = app.species_index.min(found.len().saturating_sub(1));
    let mut out = vec![
        kind(app, k, &draft),
        center().gap(6.0).children([
            search(app, k, &found, index),
            button(k, "quick-add", "Quick add")
                .variant(ButtonVariant::Outline)
                .on(open(Some(RuleSection::QuickAdd)))
                .help("Add a group such as Legendaries, or the top of the ranking."),
        ]),
    ];
    let query = !app.species_search.text.trim().is_empty();
    if listing {
        out.push(list_review(app, k));
    } else if !found.is_empty() {
        let rows = found.iter().enumerate();
        out.push(
            col()
                .w_full()
                .gap(2.0)
                .children(rows.map(|(i, s)| suggestion_row(app, k, s, i == index))),
        );
    } else if query {
        out.push(note(k, "No matching Pokémon to add.").role("status"));
    }
    if chosen.is_empty() {
        if !query {
            out.push(note(
                k,
                match app.species_kind {
                    SpeciesList::Bans => "No bans",
                    SpeciesList::Exceptions => "No exceptions",
                },
            ));
        }
        return panel(k).children(out);
    }
    let long = chosen.len() > SHORT_LIST;
    let hidden = if long && !app.all_species {
        chosen.len() - SHORT_LIST
    } else {
        0
    };
    if long {
        out.push(
            button(
                k,
                "species-show-all",
                if hidden > 0 {
                    format!("Show all {}", chosen.len())
                } else {
                    "Show fewer".to_owned()
                },
            )
            .ghost()
            .size(ControlSize::Small)
            .on(|s, _| s.all_species = !s.all_species),
        );
    }
    out.push(col().w_full().children(chosen[hidden..].iter().map(|id| {
        let name = name_of(app, id);
        center().key(format!("species-{id}")).min_h(28.0).children([
            ts(k, name.clone(), 13.0, None)
                .max_lines(2)
                .grow(1.0)
                .min_w(0.0)
                .shrink()
                .help(name.clone()),
            button(k, &format!("species-remove-{id}"), "×")
                .ghost()
                .on({
                    let id = (*id).clone();
                    move |s, _| s.remove_species(&id)
                })
                .label(format!("Remove {name}"))
                .help(format!("Remove {name}")),
        ])
    })));
    panel(k).children(out)
}

fn group_box(k: &Kit, status: &GroupStatus) -> El {
    let (group, on) = (status.group, status.state == GroupState::On);
    let help = match status.state {
        GroupState::Covered => Some("The list already covers these forms."),
        GroupState::Empty => Some("Turn on Shadow or Mega in the cup rules to add these."),
        _ => None,
    };
    let check = Checkbox::new(on || status.state == GroupState::Covered)
        .indeterminate(status.state == GroupState::Partial)
        .disabled(matches!(
            status.state,
            GroupState::Covered | GroupState::Empty
        ))
        .on_toggle(move |s: &mut Studio| s.toggle_group(group, on))
        .label(status.label)
        .build(k);
    let line = center()
        .key(format!("group-row-{}", status.name))
        .h(32.0)
        .children([
            keyed(check, format!("group-{}", status.name)),
            spacer(),
            note(k, status.count.to_string()),
        ]);
    match help {
        Some(help) => line.help(help),
        None => line,
    }
}

/// The quick filters, and the top of the official league ranking.
pub fn quick_add(v: &V) -> El {
    let (app, k) = (v.app, v.k);
    let draft = inputs(&app.editor);
    let all = groups(&draft, app.species_kind).unwrap_or_default();
    let section = |name: &str, columns: usize, part: &[GroupStatus]| {
        let rows = part.chunks(columns).enumerate().map(|(i, line)| {
            row()
                .key(format!("{name}-{i}"))
                .w_full()
                .children(line.iter().enumerate().map(|(c, status)| {
                    let cell = group_box(k, status).w_frac(1.0 / columns as f32);
                    match (columns, c) {
                        (1, _) => cell,
                        (_, 0) => cell.pr(10.0),
                        _ => cell.pl(10.0),
                    }
                }))
        });
        group()
            .key(name.to_owned())
            .gap(2.0)
            .child(label(k, name))
            .children(rows)
    };
    let ranking = league(&draft).ok().map(|league| {
        let tops = TOP_RANKS.map(|n| {
            let added = app.species_kind.missing(&draft, league.first(n)).is_empty();
            button(k, &format!("top-{n}"), format!("Top {n}"))
                .variant(ButtonVariant::Outline)
                .size(ControlSize::Small)
                .disabled(added)
                .on(move |s, _| s.add_top(n))
        });
        group().key("Ranking").children([
            label(k, format!("{} ranking", league.name)),
            row().w_full().gap(6.0).flex_wrap().children(tops),
            note(k, "Official Overall list. Bans do not change it.").max_lines(2),
        ])
    });
    col()
        .w_full()
        .gap(18.0)
        .child(kind(app, k, &draft))
        .children(ranking)
        .children([
            section("Categories", 1, &all[..all.len().min(6)]),
            section("Regional forms", 2, all.get(6..10).unwrap_or_default()),
            section("Generations", 2, all.get(10..).unwrap_or_default()),
        ])
}
