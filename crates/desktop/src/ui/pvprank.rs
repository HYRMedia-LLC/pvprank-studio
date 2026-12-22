//! The PvPRank tab of the library: public formats, a link preview and the roster summary.

use rune::{El, ScrollSpec, col};
use rune_kit::ButtonVariant;
use rune_kit::shell::SidebarRow;
use studio_formats::Draft;

use super::*;
use crate::studio::{FormatPreview, Studio};

/// The rules of `draft` as one sentence each.
pub fn rule_lines(k: &Kit, draft: &Draft) -> Vec<El> {
    let sentence = |text: String| {
        let lines = text.chars().count().div_ceil(60) + 1;
        note(k, text).selectable(true).max_lines(lines)
    };
    let mut lines: Vec<_> = draft.describe().into_iter().map(sentence).collect();
    if let Some(team) = draft.advanced.as_ref().and_then(|a| a.roster.as_ref()) {
        lines.push(label(k, "Team rules"));
        lines.extend(team.describe().into_iter().map(sentence));
    }
    lines
}

fn review(v: &V, preview: &FormatPreview) -> El {
    let k = v.k;
    let draft = &preview.draft;
    col().w_full().grow(1.0).min_h(0.0).gap(12.0).children([
        heading(k, draft.name.clone()).max_lines(2),
        note(
            k,
            format!(
                "{}  ·  {} eligible forms",
                scenario_level(draft, true),
                count(preview.count)
            ),
        ),
        line(k),
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .gap(7.0)
            .children(rule_lines(k, draft)),
        center().children([
            button(k, "open-pvprank", "Open local copy")
                .variant(ButtonVariant::Submit)
                .on({
                    let draft = draft.clone();
                    move |s, _| s.open_format(draft.clone(), None)
                }),
            button(k, "back-pvprank", "Back").on(|s, _| s.back_to_formats()),
        ]),
    ])
}

pub fn panel(v: &V) -> El {
    let (app, k) = (v.app, v.k);
    if let Some(preview) = &app.format_preview {
        return review(v, preview);
    }
    let link = clearable(&app.link, |s| &mut s.link, Studio::link_edited)
        .placeholder("https://pvprank.win/f/…")
        .disabled(app.exchanging);
    let mut out = vec![
        label(k, "Public format link or slug"),
        center().children([
            keyed(link.build(k), "pvprank-link").grow(1.0),
            button(k, "fetch-pvprank", "Preview")
                .variant(ButtonVariant::Submit)
                .disabled(app.exchanging || app.link.text.trim().is_empty())
                .on(|s, _| s.fetch_format(s.link.text.clone())),
        ]),
        center().children([
            button(
                k,
                "browse-pvprank",
                if app.published.is_some() {
                    "Refresh formats"
                } else {
                    "Browse public formats"
                },
            )
            .disabled(app.exchanging)
            .on(|s, _| s.browse_published()),
            button(k, "import-pvprank", "Import PvPRank JSON")
                .disabled(app.exchanging)
                .on(|s, tx| s.import(tx)),
        ]),
    ];
    match &app.published {
        Some(list) if !app.exchanging && list.is_empty() => {
            out.push(note(k, "No published formats."))
        }
        Some(list) if !app.exchanging => out.push(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .gap(4.0)
                .children(list.iter().map(|p| {
                    keyed(
                        SidebarRow::new(p.name.clone())
                            .selected(false)
                            .depth(0)
                            .subtitle(p.slug.clone())
                            .height(45.0)
                            .detail(format!("{}  ·  Level {}", cap(p.league), p.level_cap))
                            .on_select({
                                let slug = p.slug.clone();
                                move |s: &mut Studio, _| s.fetch_format(slug.clone())
                            })
                            .build(k),
                        format!("published-{}", p.slug),
                    )
                })),
        ),
        _ => {}
    }
    col().w_full().grow(1.0).min_h(0.0).gap(12.0).children(out)
}
