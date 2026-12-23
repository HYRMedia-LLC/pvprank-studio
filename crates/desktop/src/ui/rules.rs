//! The cup rules pane: the overview, the type filters and the Gardevoir example.

use rune::{El, ScrollSpec, col, row, spacer};
use rune_kit::shell::SidebarRow;
use rune_kit::{ButtonVariant, Checkbox, ControlSize, Kit, Switch, glyphs};

use super::quick_add::{quick_add, species_editor};
use super::*;
use crate::draft::{
    Editor, GardevoirFast, GardevoirForms, gardevoir_ban, gardevoir_example, gardevoir_move, inputs,
};
use crate::studio::{RuleSection, Studio, TypeFilter};

/// A handler that opens `section` of the pane, or the overview.
pub fn open(section: Option<RuleSection>) -> impl Fn(&mut Studio, &mut Tx) + 'static {
    move |s, tx| s.open_rule_section(section, tx)
}

fn section_title(section: RuleSection) -> &'static str {
    match section {
        RuleSection::Types => "Type filters",
        RuleSection::QuickAdd => "Quick add",
        RuleSection::Gardevoir => "Gardevoir example",
        RuleSection::Conditions => "Conditions",
        RuleSection::Team => "Team rules",
        RuleSection::Name => "",
    }
}

pub fn group() -> El {
    col().gap(8.0).w_full()
}

pub fn panel(k: &Kit) -> El {
    group()
        .padding(12.0)
        .radius(12.0)
        .border(1.0, k.c.border_muted)
}

/// A row of the overview that shows the rules of a section and opens it.
pub fn rule_row(
    k: &Kit,
    key: &'static str,
    title: &str,
    section: RuleSection,
    rules: &[String],
    count: Option<El>,
) -> El {
    let mut head = vec![note(k, title), spacer()];
    if rules.is_empty() {
        head.push(note(k, "None"));
    }
    head.extend(count);
    head.push(note_at(k, "›", 17.0));
    let mut body = vec![center().h(24.0).children(head)];
    let texts = rules.iter().enumerate();
    body.extend(texts.map(|(i, text)| label(k, text.clone()).key(format!("rule-{i}"))));
    let spoken = match rules {
        [] => format!("{title}, none"),
        rules => format!("{title}, {}", rules.join(", ")),
    };
    table_row(
        k,
        false,
        true,
        open(Some(section)),
        None,
        vec![group().gap(4.0).children(body)],
    )
    .key(key)
    .w_full()
    .radius(6.0)
    .cursor(rune::Cursor::Pointer)
    .label(spoken)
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

fn gardevoir_editor(v: &V) -> El {
    let k = v.k;
    let editor = &v.app.editor;
    let draft = inputs(editor);
    let ban = GardevoirForms::of(&draft);
    let fast = GardevoirFast::of(&draft);
    let e1 = editor.clone();
    let bans = segmented(
        &["Banned", "Regular", "Both"],
        GardevoirForms::ALL.iter().position(|c| *c == ban),
        "Gardevoir forms",
        move |s, i, _| s.edit_rules(gardevoir_ban(&e1, GardevoirForms::ALL[i])),
    )
    .fit()
    .build(k);
    let e2 = editor.clone();
    let moves = segmented(
        &["Auto", "Confusion", "Charm"],
        GardevoirFast::CHOICES.iter().position(|c| *c == fast),
        "Gardevoir fast move",
        move |s, i, _| s.edit_rules(gardevoir_move(&e2, GardevoirFast::CHOICES[i])),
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
                match fast {
                    GardevoirFast::Auto => "The engine chooses moves for each form.",
                    GardevoirFast::Confusion | GardevoirFast::Charm => "Both forms use Synchronoise and Triple Axel as charged moves.",
                    GardevoirFast::Custom => "Custom moves are set. A choice here replaces them for both forms.",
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
    let mut levels = vec![40, 41, 50, 51];
    if !levels.contains(&d.level_cap) {
        levels.insert(0, d.level_cap);
    }
    let labels: Vec<String> = levels
        .iter()
        .map(|level| format!("Level {level}"))
        .collect();
    let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
    let current = format!("Level {}", d.level_cap);
    let base = editor.clone();
    let level = select(v, "level", &labels, Some(&current), move |s, chosen, _| {
        if let Some(Ok(level)) = chosen.strip_prefix("Level ").map(str::parse) {
            let mut next = base.clone();
            next.draft.level_cap = level;
            s.edit_rules(next);
        }
    });
    rules.push(center().children([
        note(k, "Level cap"),
        spacer(),
        keyed(build_select(v, level), "level").label("Level cap"),
    ]));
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
    rules.push(conditions::overview(v));
    rules.push(team::overview(v));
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
            note(k, "Matchup shields")
                .help("Matchups, Balance and Meta use this setting. The official rankings do not."),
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
        Some(RuleSection::QuickAdd) => quick_add(v),
        Some(RuleSection::Gardevoir) => gardevoir_editor(v),
        Some(RuleSection::Conditions) => conditions::conditions(v),
        Some(RuleSection::Team) => team::team_rules(v),
        _ => overview(v, example),
    };
    out.push(
        col()
            .key("editor")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .padding(1.0)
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
            .on(|s, tx| {
                s.save(false);
                focus_on(tx, "save-status");
            }),
        ]),
    );
    out.push(
        result_text(k, note(k, status).truncate())
            .role("status")
            .key("save-status"),
    );
    col()
        .w_full()
        .h_full()
        .px(16.0)
        .py(16.0)
        .gap(12.0)
        .children(out)
}
