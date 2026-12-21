//! The sidebar, the league list and the new format setup.

use rune::{El, ScrollSpec, col, el, row, spacer};
use rune_kit::shell::SidebarRow;
use rune_kit::{ButtonVariant, ControlSize, Kit, Switch, glyphs};
use std::collections::HashMap;
use studio_formats::Draft;
use studio_library::Revision;

use super::*;
use crate::draft::{named, project_roots, willpower};
use crate::studio::{Appearance, Job, Saved, Screen, Studio};

pub const LEAGUES: [(&str, i32, &str); 4] = [
    ("Little League", 500, "#3fb4a4"),
    ("Great League", 1500, "#6099ea"),
    ("Ultra League", 2500, "#e7a33f"),
    ("Master League", 10000, "#ad82dc"),
];

fn league_name(cp: i32) -> String {
    LEAGUES
        .iter()
        .find(|l| l.1 == cp)
        .map_or_else(|| cap(cp), |l| l.0.to_owned())
}

fn limit(cp: i32) -> String {
    if cp == 10000 {
        "No limit".into()
    } else {
        cap(cp)
    }
}

pub const MARK: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24">
  <path d="M2 5L12 1L22 5V12Q22 18 12 23Q2 18 2 12Z" fill="#36374d" stroke="#bac2de" stroke-width="1.5"/>
  <path d="M4 6L12 3L20 6L12 10Z" fill="#a970e7"/>
  <path d="M5 11L12 14L19 11" fill="none" stroke="#f6bf5a" stroke-width="2"/>
  <path d="M6 15L12 18L18 15" fill="none" stroke="#70a8fc" stroke-width="2"/>
</svg>"##;

/// The stacked layers of a league icon: one more layer for each higher league.
pub fn layers(index: usize, color: &str) -> String {
    let y = 12 - index as i32 * 2;
    let paths: String = (0..index)
        .map(|i| format!(r#"<path d="M2 {}l12 5 12-5"/>"#, y + 4 * (i as i32 + 1)))
        .collect();
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="26">
    <g stroke="{color}" stroke-width="1.5" stroke-linejoin="round" fill="none">
    <path d="M2 {y}l12-5 12 5-12 5Z" fill="{color}" fill-opacity=".15"/>{paths}</g></svg>"#
    )
}

/// Every SVG the window draws, with its width in points.
pub fn icons() -> Vec<(String, f32)> {
    let mut icons = vec![(MARK.to_owned(), 21.0)];
    icons.extend(
        LEAGUES
            .iter()
            .enumerate()
            .map(|(i, l)| (layers(i, l.2), 28.0)),
    );
    icons
}

struct Project<'a> {
    root: String,
    revision: &'a Revision,
    selected: bool,
}

fn recent_projects<'a>(revisions: &'a [Revision], saved: Option<&Saved>) -> Vec<Project<'a>> {
    let roots = project_roots(revisions);
    let selected = saved.and_then(|s| roots.get(&s.id));
    let mut seen = HashMap::new();
    let mut projects = Vec::new();
    for revision in revisions {
        let root = roots[&revision.id].clone();
        if seen.insert(root.clone(), ()).is_none() {
            projects.push(Project {
                selected: Some(&root) == selected,
                root,
                revision,
            });
        }
    }
    projects
}

fn row_el(k: &Kit, key: &str, r: SidebarRow, select: fn(&mut Studio)) -> El {
    keyed(
        r.on_select(move |s: &mut Studio, _| select(s)).build(k),
        key.to_owned(),
    )
}

pub fn sidebar(v: &V) -> El {
    let (app, k) = (v.app, v.k);
    let query = app.sidebar_search.text.trim().to_lowercase();
    let matches = |d: &Draft| d.name.to_lowercase().contains(&query);
    let revisions = app.revisions.as_deref().unwrap_or(&[]);
    let recent: Vec<Project> = recent_projects(revisions, app.saved.as_ref())
        .into_iter()
        .filter(|p| matches(&p.revision.draft))
        .collect();
    let bundled: Vec<_> = app
        .community
        .iter()
        .flatten()
        .filter(|c| matches(&c.draft))
        .collect();
    let blocked = app.saving || app.job == Some(Job::Optimize) || app.publication.busy;
    let group = |name: &str, total: usize| {
        rune::text(format!("{name}  {total}"))
            .font(label_font(k))
            .color(k.c.text_muted)
            .wrap()
            .pt(16.0)
            .pl(9.0)
    };
    let example = willpower();
    let cup = |draft: &Draft, key: String, id: Option<&str>, active: bool| {
        let initials: String = draft
            .name
            .split_whitespace()
            .filter_map(|w| w.chars().next())
            .take(2)
            .collect::<String>()
            .to_uppercase();
        let selected = app.screen == Screen::Workspace && active;
        let (copy, revision) = (draft.clone(), id.map(str::to_owned));
        let open = move |s: &mut Studio, _: &mut Tx| s.open_format(copy.clone(), revision.clone());
        let mut top = vec![
            ts(k, initials, 10.0, Some(SEMIBOLD))
                .color(k.c.text_accent)
                .fill(k.c.pressed)
                .radius(4.0)
                .padding(2.0),
            note(k, league_name(draft.cp)),
            spacer(),
        ];
        if let Some(id) = id {
            let latest = selected && app.saved.as_ref().is_some_and(|s| s.id != id);
            top.push(
                note(
                    k,
                    if latest {
                        format!("Latest #{id}")
                    } else {
                        format!("#{id}")
                    },
                )
                .truncate()
                .shrink(),
            );
        }
        table_row(
            k,
            selected,
            !blocked,
            open,
            id.map(str::to_owned),
            vec![col().w_full().gap(5.0).children([
                center().gap(6.0).children(top),
                ts(k, draft.name.clone(), 14.0, Some(SEMIBOLD)).truncate(),
            ])],
        )
        .key(key)
        .items_center()
        .w_full()
        .gap(8.0)
        .radius(7.0)
        .px(10.0)
        .h(65.0)
        .cursor(if blocked {
            rune::Cursor::Default
        } else {
            rune::Cursor::Pointer
        })
        .label(draft.name.clone())
        .help(draft.name.clone())
    };
    let unsaved_active = |d: &Draft| app.saved.is_none() && d.name == app.editor.draft.name;

    let mut list = Vec::new();
    if !app.library_error.is_empty() {
        list.push(
            note(k, app.library_error.clone())
                .color(k.c.danger.fg)
                .max_lines(3),
        );
    }
    if !recent.is_empty() {
        list.push(group("Recent", recent.len()));
    }
    for p in recent.iter().take(6) {
        list.push(cup(
            &p.revision.draft,
            format!("recent-{}", p.root),
            Some(&p.revision.id),
            p.selected,
        ));
    }
    if recent.len() > 6 {
        list.push(row_el(
            k,
            "all-formats",
            SidebarRow::new("All revisions…"),
            Studio::open_history,
        ));
    }
    if matches(&example) {
        list.push(group("Examples", 1));
        list.push(cup(
            &example,
            "start-willpower".into(),
            None,
            unsaved_active(&example),
        ));
    }
    if !app.community_error.is_empty() {
        list.push(
            note(k, app.community_error.clone())
                .color(k.c.danger.fg)
                .max_lines(3),
        );
    }
    if !bundled.is_empty() {
        list.push(group("Community", bundled.len()));
    }
    for c in &bundled {
        list.push(cup(
            &c.draft,
            format!("bundled-{}", c.id),
            None,
            unsaved_active(&c.draft),
        ));
    }
    if recent.is_empty() && bundled.is_empty() && !matches(&example) {
        list.push(note(k, "No matching formats.").padding(10.0));
    }

    let search = clearable(&app.sidebar_search, |s| &mut s.sidebar_search, |_| {})
        .placeholder("Search formats");
    let mut out = vec![
        center().px(6.0).py(8.0).children([
            svg(k, &v.app.images, MARK, 21.0, 21.0),
            heading_at(k, "PvPRank Studio", 15.0),
        ]),
        keyed(search.build(k), "sidebar-search"),
        row_el(
            k,
            "new-format",
            SidebarRow::new("New format")
                .selected(app.screen != Screen::Workspace)
                .height(36.0)
                .icon(&glyphs::PLUS)
                .detail(if app.mac { "⌘ N" } else { "Ctrl N" }),
            Studio::new_format,
        ),
    ];
    if app.has_cup && app.screen != Screen::Workspace {
        let name = if app.editor.draft.name.is_empty() {
            "Untitled cup".to_owned()
        } else {
            app.editor.draft.name.clone()
        };
        out.push(row_el(
            k,
            "resume",
            SidebarRow::new("Return to draft")
                .subtitle(name)
                .height(45.0)
                .icon(&glyphs::FILE),
            Studio::resume,
        ));
    }
    out.push(
        col()
            .key("formats-list")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(3.0)
            .scroll(ScrollSpec::default())
            .children(list),
    );
    out.push(line(k));
    if app.screen != Screen::Workspace {
        out.push(row_el(
            k,
            "updates",
            SidebarRow::new(app.update_label()),
            |s| s.show_updates(true),
        ));
    }
    out.push(row_el(
        k,
        "formats",
        SidebarRow::new("Formats & history").icon(&glyphs::FOLDER_OPEN),
        Studio::open_history,
    ));
    let labels: Vec<&str> = Appearance::ALL.iter().map(|a| a.label()).collect();
    let appearance = select(
        v,
        "appearance",
        &labels,
        Some(app.theme.label()),
        |s, chosen, _| {
            s.set_theme(Appearance::parse(chosen).unwrap_or(Appearance::System));
        },
    )
    .label("Appearance");
    out.push(center().px(5.0).children([
        note(k, "Appearance"),
        spacer(),
        keyed(build_select(v, appearance), "appearance"),
    ]));
    if !app.theme_error.is_empty() {
        out.push(note(k, app.theme_error.clone()).color(k.c.danger.fg));
    }
    col()
        .w_full()
        .h_full()
        .fill(k.c.page)
        .px(10.0)
        .pb(14.0)
        .gap(8.0)
        .children(out)
}

fn choose_league(v: &V) -> El {
    let (app, k) = (v.app, v.k);
    let action = |key: &str, label: &str, press: fn(&mut Studio)| {
        button(k, key, label)
            .ghost()
            .size(ControlSize::Large)
            .on(move |s, _| press(s))
    };
    let leagues = LEAGUES
        .iter()
        .enumerate()
        .map(|(index, &(name, cp, color))| {
            let draft = Draft {
                cp,
                ..app.setup.clone()
            };
            table_row(
                k,
                false,
                true,
                move |s, _| s.choose_setup(draft.clone()),
                None,
                vec![
                    svg(k, &v.app.images, &layers(index, color), 28.0, 26.0),
                    ts(k, name, 15.0, Some(MEDIUM)),
                    spacer(),
                    note_at(k, limit(cp), 14.0),
                    note_at(k, "›", 20.0),
                ],
            )
            .key(format!("league-{cp}"))
            .items_center()
            .w_full()
            .gap(15.0)
            .h(52.0)
            .radius(8.0)
            .px(6.0)
            .cursor(rune::Cursor::Pointer)
            .label(name)
        });
    col().w(520.0).gap(20.0).children([
        heading_at(k, "Choose a league", 24.0),
        col().w_full().gap(2.0).children(leagues),
        line(k),
        center().children([
            action("open-format", "Open format", Studio::open_history),
            spacer(),
            action("import-rules", "Import rules…", Studio::import_rules),
        ]),
    ])
}

fn setup(v: &V) -> El {
    let (app, k) = (v.app, v.k);
    let draft = &app.setup;
    let change = |patch: Draft| move |s: &mut Studio, _: &mut Tx| s.choose_setup(patch.clone());
    let ghost = |key: &str, label: String, press: Handler| {
        button(k, key, label)
            .ghost()
            .size(ControlSize::Large)
            .on(press)
    };
    let name = input(
        &app.setup_name,
        |s| &mut s.setup_name,
        Studio::setup_renamed,
    )
    .placeholder("Format name")
    .large();
    let choices = (0..6).map(|i| {
        row()
            .key(format!("choices-{i}"))
            .w_full()
            .gap(8.0)
            .children(types().iter().skip(i * 3).take(3).map(|(ty, color)| {
                let selected = draft.types.contains(ty);
                let next: Vec<String> = if selected {
                    draft.types.iter().filter(|t| *t != ty).cloned().collect()
                } else {
                    draft.types.iter().cloned().chain([ty.clone()]).collect()
                };
                let mut cells = vec![
                    el().w(9.0).h(9.0).radius(5.0).fill(*color),
                    ts(k, title(ty), 14.0, None),
                    spacer(),
                ];
                if selected {
                    cells.push(note(k, "✓").color(k.c.text_accent));
                }
                table_row(
                    k,
                    selected,
                    true,
                    change(Draft {
                        types: next,
                        ..draft.clone()
                    }),
                    None,
                    cells,
                )
                .key(format!("choose-{ty}"))
                .w(168.0)
                .items_center()
                .gap(8.0)
                .px(9.0)
                .h(35.0)
                .radius(6.0)
                .cursor(rune::Cursor::Pointer)
                .label(format!(
                    "{}{}",
                    title(ty),
                    if selected { ", allowed" } else { "" }
                ))
            }))
    });
    let toggle = |key: &str, label: &str, checked: bool, next: Draft| {
        keyed(
            Switch::new(checked)
                .control_size(ControlSize::Mini)
                .disabled(false)
                .on_toggle(move |s: &mut Studio| s.choose_setup(next.clone()))
                .label(label)
                .build(k),
            key.to_owned(),
        )
    };
    let status = if !app.setup_error.is_empty() {
        note(k, app.setup_error.clone())
            .color(k.c.danger.fg)
            .shrink()
    } else {
        note(
            k,
            match app.eligible {
                None => "Checking eligibility…".to_owned(),
                Some(n) => format!("{} eligible forms", count(n)),
            },
        )
        .role("status")
    };
    col().w(520.0).gap(17.0).children([
        center().children([
            ghost(
                "back-league",
                format!("←  {}", league_name(draft.cp)),
                Box::new(|s, _| s.back_to_leagues()),
            ),
            note_at(k, limit(draft.cp), 13.0),
        ]),
        keyed(name.build(k), "setup-name"),
        center().h(32.0).children([
            ts(k, "Eligible types", k.ty.ui.size, Some(SEMIBOLD)),
            spacer(),
            if draft.types.is_empty() {
                note(k, "All types allowed")
            } else {
                ghost(
                    "clear-types",
                    "Clear selection".into(),
                    Box::new(change(Draft {
                        types: vec![],
                        ..draft.clone()
                    })),
                )
            },
        ]),
        col().w_full().gap(5.0).children(choices),
        center().gap(22.0).children([
            toggle(
                "setup-shadow",
                "Shadow",
                draft.shadows,
                Draft {
                    shadows: !draft.shadows,
                    ..draft.clone()
                },
            ),
            toggle(
                "setup-mega",
                "Mega",
                draft.megas,
                Draft {
                    megas: !draft.megas,
                    ..draft.clone()
                },
            ),
        ]),
        line(k),
        center().children([
            status,
            spacer(),
            button(k, "create-format", "Create format  →")
                .size(ControlSize::ExtraLarge)
                .variant(ButtonVariant::Submit)
                .disabled(!app.eligible.is_some_and(|n| n > 0))
                .on({
                    let draft = named(draft);
                    move |s, _| s.open_format(draft.clone(), None)
                }),
        ]),
    ])
}

pub fn start(v: &V) -> El {
    let content = if v.app.screen == Screen::League {
        choose_league(v)
    } else {
        setup(v)
    };
    col()
        .w_full()
        .h_full()
        .items_center()
        .justify_center()
        .pb(32.0)
        .child(content)
}
