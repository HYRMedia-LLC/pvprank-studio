//! The cup rules pane: the overview, the type filters and the Gardevoir example.

use rune::{El, ScrollSpec, col, row, spacer};
use rune_kit::shell::SidebarRow;
use rune_kit::{ButtonVariant, Checkbox, ControlSize, Kit, Switch, glyphs};

use super::*;
use crate::draft::{Editor, gardevoir_ban, gardevoir_example, gardevoir_move, inputs};
use crate::studio::{Pokemon, RuleSection, SpeciesKind, Studio, TypeFilter};

/// A handler that opens `section` of the pane, or the overview.
fn open(section: Option<RuleSection>) -> impl Fn(&mut Studio, &mut Tx) + 'static {
    move |s, tx| s.open_rule_section(section, tx)
}

fn section_title(section: RuleSection) -> &'static str {
    match section {
        RuleSection::Types => "Type filters",
        RuleSection::Gardevoir => "Gardevoir example",
        RuleSection::Name => "",
    }
}

fn group() -> El {
    col().gap(8.0).w_full()
}

fn panel(k: &Kit) -> El {
    group()
        .padding(12.0)
        .radius(12.0)
        .border(1.0, k.c.border_muted)
}

fn switch(k: &Kit, key: &str, label: &str, checked: bool, next: Editor) -> El {
    keyed(
        Switch::new(checked)
            .control_size(ControlSize::Mini)
            .disabled(false)
            .on_toggle(move |s: &mut Studio| s.edit_rules(next.clone()))
            .label(label)
            .build(k),
        key.to_owned(),
    )
}

fn type_summary(e: &Editor) -> String {
    let d = &e.draft;
    let allowed = if d.types.is_empty() {
        "All types".to_owned()
    } else {
        format!(
            "Allow {}",
            d.types
                .iter()
                .map(|t| title(t))
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    let excluded = if d.excluded_types.is_empty() {
        String::new()
    } else {
        format!("  ·  {} excluded", d.excluded_types.len())
    };
    let both = format!("{allowed}{excluded}");
    if both.chars().count() <= 30 {
        both
    } else {
        format!("{} types allowed{excluded}", d.types.len())
    }
}

fn type_editor(v: &V) -> El {
    let (app, k) = (v.app, v.k);
    let editor = &app.editor;
    let allowed = app.type_filter == TypeFilter::Types;
    let pick = |e: &Editor| {
        if allowed {
            e.draft.types.clone()
        } else {
            e.draft.excluded_types.clone()
        }
    };
    let selected = pick(editor);
    let set = |e: &Editor, chosen: Vec<String>, other: Vec<String>| {
        let mut next = e.clone();
        if allowed {
            next.draft.types = chosen;
            next.draft.excluded_types = other;
        } else {
            next.draft.excluded_types = chosen;
            next.draft.types = other;
        }
        next
    };
    let other = if allowed {
        editor.draft.excluded_types.clone()
    } else {
        editor.draft.types.clone()
    };
    let allow_label = format!(
        "Allow  {}",
        if editor.draft.types.is_empty() {
            "all".to_owned()
        } else {
            editor.draft.types.len().to_string()
        }
    );
    let exclude_label = format!("Exclude  {}", editor.draft.excluded_types.len());
    let filter = segmented(
        &[allow_label.as_str(), exclude_label.as_str()],
        Some(if allowed { 0 } else { 1 }),
        "Type filter",
        |s, i, _| {
            s.type_filter = if i == 0 {
                TypeFilter::Types
            } else {
                TypeFilter::ExcludedTypes
            }
        },
    )
    .fit()
    .build(k);
    let all = types();
    let rows = all.chunks(2).enumerate().map(|(i, pair)| {
        row()
            .key(format!("types-{i}"))
            .w_full()
            .children(pair.iter().map(|(ty, _)| {
                let on = selected.contains(ty);
                let next = if !on {
                    set(
                        editor,
                        selected.iter().cloned().chain([ty.clone()]).collect(),
                        other.iter().filter(|t| *t != ty).cloned().collect(),
                    )
                } else {
                    set(
                        editor,
                        selected.iter().filter(|t| *t != ty).cloned().collect(),
                        other.clone(),
                    )
                };
                keyed(
                    Checkbox::new(on)
                        .indeterminate(false)
                        .disabled(false)
                        .on_toggle(move |s: &mut Studio| s.edit_rules(next.clone()))
                        .label(title(ty))
                        .build(k),
                    format!("type-{ty}"),
                )
                .w_frac(0.5)
                .h(32.0)
            }))
    });
    col().w_full().gap(14.0).children([
        keyed(filter, "type-filter"),
        note(
            k,
            if !allowed {
                "Exclude any form that has a selected type."
            } else {
                "Match at least one selected type. Leave all boxes empty to allow any type."
            },
        )
        .min_h(28.0),
        col().w_full().children(rows),
        button(
            k,
            "clear-types",
            if allowed {
                "Clear allowed types"
            } else {
                "Clear exclusions"
            },
        )
        .variant(ButtonVariant::Outline)
        .size(ControlSize::Large)
        .disabled(selected.is_empty())
        .on(edit(set(editor, vec![], other.clone()))),
    ])
}

fn species_matches<'a>(app: &'a Studio, selected: &[String]) -> Vec<&'a Pokemon> {
    let query = app
        .species_search
        .text
        .trim()
        .to_lowercase()
        .replace('_', " ");
    if query.is_empty() {
        return vec![];
    }
    let mut matches: Vec<&Pokemon> = app
        .pokemon
        .iter()
        .filter(|p| {
            !selected.contains(&p.id)
                && (p.name.to_lowercase().contains(&query)
                    || p.id.replace('_', " ").contains(&query))
        })
        .collect();
    let starts = |p: &Pokemon| p.name.to_lowercase().starts_with(&query);
    matches.sort_by(|a, b| {
        starts(b)
            .cmp(&starts(a))
            .then(
                a.name
                    .encode_utf16()
                    .count()
                    .cmp(&b.name.encode_utf16().count()),
            )
            .then_with(|| {
                a.name
                    .to_lowercase()
                    .cmp(&b.name.to_lowercase())
                    .then(a.name.cmp(&b.name))
            })
    });
    matches.truncate(5);
    matches
}

fn species_editor(v: &V) -> El {
    let (app, k) = (v.app, v.k);
    let draft = inputs(&app.editor);
    let list = match app.species_kind {
        SpeciesKind::Bans => draft.bans,
        SpeciesKind::Exceptions => draft.exceptions,
    };
    let mut chosen: Vec<String> = Vec::new();
    for id in list {
        if !chosen.contains(&id) {
            chosen.push(id);
        }
    }
    let matches = species_matches(app, &chosen);
    let index = app.species_index.min(matches.len().saturating_sub(1));
    let current = matches.get(index).copied();
    let name_for = |id: &str| {
        app.pokemon
            .iter()
            .find(|p| p.id == id)
            .map_or_else(|| title(id), |p| p.name.clone())
    };
    let bans = app.species_kind == SpeciesKind::Bans;
    let help = if bans {
        "A species ban includes its Shadow and XS forms."
    } else {
        "An exception allows the selected form through bans and type filters."
    };
    let mut search = clearable(
        &app.species_search,
        |s| &mut s.species_search,
        |s| s.species_index = 0,
    )
    .large()
    .placeholder("Find Pokémon");
    if let Some(p) = current {
        let id = p.id.clone();
        search = search.on_submit(move |s: &mut Studio, _| s.toggle_species(&id));
    }
    let search = keyed(search.build(k), "species-search")
        .label("Find Pokémon")
        .help(help);
    let total = matches.len();
    let has_query = !app.species_search.text.is_empty();
    let mut field = col().w_full().child(search);
    if current.is_some() || has_query {
        // The arrow keys move through the matches, and Escape clears the search.
        field = field.on_key_preview(move |s: &mut Studio, ev, tx| {
            if total > 0 && keys("down", ev, tx) {
                s.species_index = (index + 1) % total;
            } else if total > 0 && keys("up", ev, tx) {
                s.species_index = (index + total - 1) % total;
            } else if has_query && !tx.key_repeat() && keys("escape", ev, tx) {
                set_species_search(s, "");
            } else {
                return false;
            }
            true
        });
    }
    let kind = segmented(
        &["Bans", "Exceptions"],
        Some(if bans { 0 } else { 1 }),
        "Bans and exceptions",
        |s, i, _| {
            s.species_kind_picked(if i == 0 {
                SpeciesKind::Bans
            } else {
                SpeciesKind::Exceptions
            })
        },
    )
    .fit()
    .build(k);
    let mut out = vec![keyed(kind, "species-kind"), field];
    if !app.species_search.text.trim().is_empty() && current.is_none() {
        out.push(note(k, "No matching Pokémon to add.").role("status"));
    }
    if current.is_some() {
        out.push(
            col()
                .w_full()
                .gap(2.0)
                .children(matches.iter().enumerate().map(|(i, p)| {
                    table_row(
                        k,
                        i == index,
                        true,
                        {
                            let id = p.id.clone();
                            move |s: &mut Studio, _: &mut Tx| s.toggle_species(&id)
                        },
                        None,
                        vec![col().w_full().gap(2.0).children([
                            ts(k, p.name.clone(), 13.0, Some(MEDIUM)).truncate(),
                            center().children(p.types.iter().map(|t| type_name(k, t))),
                        ])],
                    )
                    .key(format!("species-add-{}", p.id))
                    .w_full()
                    .padding(6.0)
                    .radius(6.0)
                    .cursor(rune::Cursor::Pointer)
                    .label(format!(
                        "{}{}",
                        if bans { "Ban " } else { "Allow " },
                        p.name
                    ))
                    .help(p.name.clone())
                })),
        );
    }
    if !chosen.is_empty() {
        out.push(col().w_full().children(chosen.iter().map(|id| {
            let name = name_for(id);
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
                        let id = id.clone();
                        move |s, _| s.toggle_species(&id)
                    })
                    .label(format!("Remove {name}"))
                    .help(format!("Remove {name}")),
            ])
        })));
    } else if app.species_search.text.trim().is_empty() {
        out.push(note(k, if bans { "No bans" } else { "No exceptions" }));
    }
    panel(k).children(out)
}

fn set_species_search(s: &mut Studio, text: &str) {
    crate::studio::set_text(&mut s.species_search, text);
    s.species_index = 0;
}

fn gardevoir_editor(v: &V) -> El {
    let k = v.k;
    let editor = &v.app.editor;
    let draft = inputs(editor);
    let ban = if draft.bans.iter().any(|b| b == "gardevoir") {
        0
    } else if draft.bans.iter().any(|b| b == "gardevoir_shadow") {
        1
    } else {
        2
    };
    let moves: Vec<_> = draft
        .moves
        .iter()
        .filter(|o| o.id == "gardevoir" || o.id == "gardevoir_shadow")
        .collect();
    let preset = moves.len() == 2
        && moves.iter().all(|o| {
            o.fast == moves[0].fast
                && o.charged.iter().any(|c| c == "SYNCHRONOISE")
                && o.charged.iter().any(|c| c == "TRIPLE_AXEL")
        });
    let fast = if moves.is_empty() {
        "auto".to_owned()
    } else if preset {
        moves[0].fast.clone()
    } else {
        "custom".to_owned()
    };
    const BANS: [&str; 3] = ["ban", "regular", "both"];
    const MOVES: [&str; 3] = ["auto", "CONFUSION", "CHARM"];
    let e1 = editor.clone();
    let bans = segmented(
        &["Banned", "Regular", "Both"],
        Some(ban),
        "Gardevoir forms",
        move |s, i, _| s.edit_rules(gardevoir_ban(&e1, BANS[i])),
    )
    .fit()
    .build(k);
    let e2 = editor.clone();
    let moves = segmented(
        &["Auto", "Confusion", "Charm"],
        MOVES.iter().position(|m| *m == fast),
        "Gardevoir fast move",
        move |s, i, _| s.edit_rules(gardevoir_move(&e2, MOVES[i])),
    )
    .fit()
    .build(k);
    col().w_full().gap(20.0).children([
        group().children([
            label(k, "Gardevoir forms"),
            keyed(bans, "gardevoir"),
            note(k, "Choose Both to remove the bans on regular and Shadow Gardevoir. Other rules still apply."),
        ]),
        group().children([
            label(k, "Gardevoir fast move"),
            keyed(moves, "fast"),
            note(
                k,
                match fast.as_str() {
                    "auto" => "The engine chooses moves for each form.",
                    "CONFUSION" | "CHARM" => "Both forms use Synchronoise and Triple Axel as charged moves.",
                    _ => "Custom moves are set. A choice here replaces them for both forms.",
                },
            ),
        ]),
    ])
}

fn overview(v: &V, example: bool) -> El {
    let (app, k) = (v.app, v.k);
    let editor = &app.editor;
    let d = &editor.draft;
    let renaming = app.rule_section == Some(RuleSection::Name);
    let type_labels = !d.types.is_empty() && d.types.len() <= 4;
    let with = |f: &dyn Fn(&mut Editor)| {
        let mut next = editor.clone();
        f(&mut next);
        next
    };
    let mut header = vec![heading_at(k, "Cup rules", 14.0), spacer()];
    header.push(if renaming {
        button(k, "rules-done", "Done").on(open(None))
    } else {
        button(k, "edit-name", "Rename")
            .ghost()
            .size(ControlSize::Small)
            .on(open(Some(RuleSection::Name)))
    });
    header.push(
        button(k, "hide-rules", "×")
            .ghost()
            .on(|s, _| s.hide_inspector())
            .label("Hide cup rules")
            .help("Hide cup rules"),
    );
    let mut rules = vec![center().children(header)];
    if renaming {
        let name = input(&app.name, |s| &mut s.name, Studio::renamed)
            .large()
            .placeholder("Cup name")
            .on_submit(move |s: &mut Studio, tx| s.open_rule_section(None, tx));
        rules.push(labelled(k, "name", name, "Cup name"));
    }
    const CPS: [(&str, i32); 4] = [
        ("500 CP", 500),
        ("1,500 CP", 1500),
        ("2,500 CP", 2500),
        ("Master", 10000),
    ];
    let labels: Vec<&str> = CPS.iter().map(|c| c.0).collect();
    let current = CPS.iter().find(|c| c.1 == d.cp).map(|c| c.0);
    let base = editor.clone();
    let cp = select(v, "cp", &labels, current, move |s, chosen, _| {
        if let Some(&(_, cp)) = CPS.iter().find(|c| c.0 == chosen) {
            let mut next = base.clone();
            next.draft.cp = cp;
            s.edit_rules(next);
        }
    });
    rules.push(center().children([
        note(k, "League"),
        spacer(),
        keyed(build_select(v, cp), "cp").label("CP limit"),
    ]));
    if d.advanced.is_some() || d.level_cap != 50 {
        rules.push(note(
            k,
            format!(
                "Level {}{}",
                d.level_cap,
                if d.advanced.is_some() {
                    "  ·  Advanced rules"
                } else {
                    ""
                }
            ),
        ));
    }
    let mut types_head = vec![note(k, "Types"), spacer()];
    if !type_labels {
        types_head.push(note(k, type_summary(editor)).truncate().shrink());
    }
    types_head.push(note_at(k, "›", 17.0));
    let mut types_body = vec![center().h(24.0).children(types_head)];
    if type_labels {
        let mut labels: Vec<El> = d.types.iter().map(|t| type_name(k, t)).collect();
        if !d.excluded_types.is_empty() {
            labels.push(note(k, format!("{} excluded", d.excluded_types.len())));
        }
        types_body.push(center().flex_wrap().children(labels));
    }
    rules.push(
        table_row(
            k,
            false,
            true,
            open(Some(RuleSection::Types)),
            None,
            vec![group().children(types_body)],
        )
        .key("edit-types")
        .w_full()
        .radius(6.0)
        .cursor(rune::Cursor::Pointer)
        .label(format!("Type filters, {}", type_summary(editor))),
    );
    rules.push(
        row().w_full().items_center().h(28.0).children([
            switch(
                k,
                "shadows",
                "Shadow",
                d.shadows,
                with(&|e| e.draft.shadows = !e.draft.shadows),
            )
            .w_frac(0.5)
            .help("Allow Shadow forms"),
            switch(
                k,
                "megas",
                "Mega",
                d.megas,
                with(&|e| e.draft.megas = !e.draft.megas),
            )
            .w_frac(0.5)
            .help("Allow Mega forms"),
        ]),
    );
    let shields_base = editor.clone();
    let shields = segmented(
        &["0", "1", "2"],
        usize::try_from(d.shields).ok().filter(|s| *s < 3),
        "Shields per side",
        move |s, i, _| {
            let mut next = shields_base.clone();
            next.draft.shields = i as i32;
            s.edit_rules(next)
        },
    )
    .width(Some(144.0))
    .build(k);
    let mut out = vec![
        panel(k).children(rules),
        species_editor(v),
        center().children([
            note(k, "Shields per side"),
            spacer(),
            keyed(shields, "shields"),
        ]),
    ];
    if example {
        out.push(keyed(
            SidebarRow::new("Gardevoir example")
                .selected(false)
                .depth(0)
                .height(32.0)
                .icon(&glyphs::CARET_RIGHT)
                .on_select(open(Some(RuleSection::Gardevoir)))
                .build(k),
            "edit-gardevoir",
        ));
    }
    col().w_full().gap(12.0).children(out)
}

pub fn rules(v: &V) -> El {
    let (app, k) = (v.app, v.k);
    let draft = inputs(&app.editor);
    let example = gardevoir_example(&draft.types);
    let section = app.rule_section;
    let unchanged = app.saved.as_ref().is_some_and(|s| s.draft == draft);
    let status = if app.saving {
        "Saving…".to_owned()
    } else if unchanged {
        format!(
            "Saved locally  ·  {}",
            app.saved.as_ref().map_or("", |s| s.id.as_str())
        )
    } else if app.saved.is_some() {
        "Unsaved edits".to_owned()
    } else {
        "Local draft".to_owned()
    };
    let large = |key: &str, label: &str| button(k, key, label).size(ControlSize::Large);
    let mut out = Vec::new();
    if let Some(s) = section.filter(|s| *s != RuleSection::Name) {
        out.push(center().h(30.0).children([
            heading(k, section_title(s)),
            spacer(),
            large("rules-done", "Done").on(open(None)),
        ]));
    }
    let body = match section {
        Some(RuleSection::Types) => type_editor(v),
        Some(RuleSection::Gardevoir) => gardevoir_editor(v),
        _ => overview(v, example),
    };
    out.push(
        col()
            .key("editor")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .child(body),
    );
    out.push(
        center().children([
            large("rule-tools", "Rule tools")
                .variant(ButtonVariant::Outline)
                .on(|s, _| s.open_tools())
                .grow(1.0)
                .help("Check eligibility, test a roster or edit advanced rules."),
            large("history", "Formats & history")
                .variant(ButtonVariant::Outline)
                .disabled(app.saving)
                .on(|s, _| s.open_history())
                .grow(1.0),
        ]),
    );
    out.push(line(k));
    out.push(
        center().gap(4.0).children([
            large("undo", "Undo")
                .ghost()
                .disabled(app.saving || app.past.is_empty())
                .on(|s, _| s.undo()),
            large("redo", "Redo")
                .ghost()
                .disabled(app.saving || app.future.is_empty())
                .on(|s, _| s.redo()),
            spacer(),
            large(
                "save",
                if app.saving {
                    "Saving…"
                } else {
                    "Save revision"
                },
            )
            .disabled(app.saving || unchanged)
            .on(|s, _| s.save(false)),
        ]),
    );
    out.push(note(k, status).truncate().role("status"));
    col()
        .w_full()
        .h_full()
        .px(16.0)
        .py(16.0)
        .gap(12.0)
        .children(out)
}
