//! The Rule tools sheet: eligibility, roster checks and advanced rules.

use rune::{El, ScrollSpec, col, spacer};
use rune_kit::{ButtonVariant, ControlSize, Dialog, SegmentedControl};

use super::workspace::sheet;
use super::*;
use crate::studio::{Studio, ToolTab, advanced_json, set_text};

pub const EXAMPLE: &str = r#"{
  "eligibility": {"not": {"tag": "legendary"}},
  "roster": {
    "budget": 6,
    "points": [{"filter": {"type": "dark"}, "cost": 2}],
    "limits": [{"filter": {"tag": "shadow"}, "max": 1}]
  },
  "selected": {"limits": [{"filter": {"type": "psychic"}, "min": 1}]}
}"#;

/// A handler that puts each value in its field.
fn fill(values: Vec<(Access, String)>) -> Handler {
    Box::new(move |s, _| {
        for (access, value) in &values {
            set_text(access(s), value);
        }
        s.tool_edited();
    })
}

pub fn rule_tools(v: &V) -> Option<El> {
    let app = v.app;
    let tool = app.tool?;
    Some(sheet(v, "rule-sheet", |v| {
        let k = v.k;
        let large = |key: &str, label: String, press: Handler| {
            button(k, key, label)
                .size(ControlSize::Large)
                .disabled(app.checking)
                .on(press)
        };
        let field = |key: &str, edit: &TextEdit, access: Access, title: &str, hint: &str| {
            labelled(
                k,
                key,
                input(edit, access, Studio::tool_edited)
                    .large()
                    .placeholder(hint)
                    .disabled(app.checking),
                title,
            )
        };
        let advanced = tool == ToolTab::Advanced;
        let action = match tool {
            ToolTab::Advanced => "Apply rules",
            ToolTab::Roster => "Check roster",
            ToolTab::Eligibility => "Explain",
        };
        let rows: Vec<String> = app.run.as_ref().map_or_else(Vec::new, |r| {
            r.report.rows.iter().take(6).map(|r| r.id.clone()).collect()
        });
        let labels: Vec<&str> = ToolTab::ALL.iter().map(|t| t.label()).collect();
        let mut tabs = SegmentedControl::new(&labels, ToolTab::ALL.iter().position(|t| *t == tool))
            .as_tabs()
            .label("Rule tools")
            .fit()
            .on_pick(|s: &mut Studio, i, _| s.tool_tab(ToolTab::ALL[i]));
        if app.checking {
            for i in 0..labels.len() {
                tabs = tabs.segment_state(i, rune_kit::State::Disabled);
            }
        }
        let body = match tool {
            ToolTab::Eligibility => {
                let mut items = vec![
                    field(
                        "form-id",
                        &app.form_id,
                        |s| &mut s.form_id,
                        "Exact form ID",
                        "gardevoir_shadow",
                    ),
                    note(
                        k,
                        "Use the ID for a regular, Shadow, regional or Mega form.",
                    ),
                ];
                if !app.selected.is_empty() {
                    let id = app.selected.clone();
                    items.push(large(
                        "selected-form",
                        format!("Use {}", app.selected),
                        fill(vec![(|s| &mut s.form_id, id)]),
                    ));
                }
                col().w_full().gap(8.0).children(items)
            }
            ToolTab::Roster => {
                let mut items = vec![
                    field(
                        "roster-ids",
                        &app.roster_ids,
                        |s| &mut s.roster_ids,
                        "Registered roster of six",
                        "Enter six form IDs, separated by commas",
                    ),
                    field(
                        "selected-ids",
                        &app.selected_ids,
                        |s| &mut s.selected_ids,
                        "Selected three (optional)",
                        "Enter three IDs from this roster",
                    ),
                ];
                if rows.len() == 6 {
                    let (roster, selected) = (rows.join(", "), rows[..3].join(", "));
                    items.push(large(
                        "example-roster",
                        "Use top six from last run".into(),
                        fill(vec![
                            (|s| &mut s.roster_ids, roster),
                            (|s| &mut s.selected_ids, selected),
                        ]),
                    ));
                }
                col().w_full().gap(10.0).children(items)
            }
            ToolTab::Advanced => {
                let json = area(
                    &app.advanced_json,
                    |s| &mut s.advanced_json,
                    9,
                    10,
                    Some(Studio::tool_edited),
                )
                .disabled(app.checking);
                let (level, reset) = (
                    app.editor.draft.level_cap.to_string(),
                    advanced_json(&app.editor.draft),
                );
                col().w_full().gap(8.0).children([
                    field("level-cap", &app.level_cap, |s| &mut s.level_cap, "Level cap (1 to 51)", "50"),
                    center().children([
                        label(k, "Advanced rules (JSON)"),
                        spacer(),
                        large("example-rules", "Load example".into(), fill(vec![(|s| &mut s.advanced_json, EXAMPLE.into())])),
                        large(
                            "reset-rules",
                            "Reset".into(),
                            fill(vec![(|s| &mut s.level_cap, level), (|s| &mut s.advanced_json, reset)]),
                        ),
                    ]),
                    keyed(json.build(k), "advanced-json").label("Advanced rules"),
                    note(
                        k,
                        "Use and, or and not for eligibility. Set limits, factions, noSharedTypes and points for roster or selected. Clear the JSON to remove advanced rules.",
                    ),
                ])
            }
        };
        let mut children = vec![keyed(tabs.build(k), "tools-tabs"), body];
        if let Some(result) = &app.result {
            let mut lines = vec![
                label(k, result.title.clone())
                    .color(if result.ok {
                        k.c.success.fg
                    } else {
                        k.c.danger.fg
                    })
                    .role("status")
                    .key("rule-verdict"),
            ];
            lines.extend(result.lines.iter().enumerate().map(|(i, line)| {
                ts(k, line.clone(), 13.0, None)
                    .selectable(true)
                    .key(format!("reason-{i}"))
            }));
            children.push(
                col()
                    .key("rule-result")
                    .w_full()
                    .gap(5.0)
                    .max_h(if advanced { 84.0 } else { 220.0 })
                    .scroll(ScrollSpec::default())
                    .children(lines),
            );
        }
        let verb = match tool {
            ToolTab::Advanced => "apply-rules",
            ToolTab::Roster => "check-roster",
            ToolTab::Eligibility => "explain",
        };
        children.push(
            center().children([
                spacer(),
                large(
                    "close-tools",
                    "Close".into(),
                    Box::new(|s, _| s.close_sheet()),
                ),
                button(k, verb, if app.checking { "Checking…" } else { action })
                    .size(ControlSize::Large)
                    .disabled(app.checking)
                    .variant(ButtonVariant::Submit)
                    .on(|s, _| s.check_rules()),
            ]),
        );
        let description = match tool {
            ToolTab::Advanced => "Apply changes before you check a form or roster.",
            ToolTab::Roster => {
                "Check the registered roster and selected team against the draft rules."
            }
            ToolTab::Eligibility => {
                "Check why a form qualifies for this draft or which rules exclude it."
            }
        };
        Dialog::new("rule-sheet", "Rule tools")
            .open(true)
            .width(620.0)
            .click_outside(true)
            .child(col().w_full().padding(16.0).gap(12.0).children(children))
            .fit()
            .description(description)
            .on_close(|s: &mut Studio| s.close_sheet())
    }))
}
