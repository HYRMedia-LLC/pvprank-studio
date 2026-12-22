//! The conditions of the cup: one line for each rule, and a list of choices with two columns.

use rune::{El, col, row, spacer, text};
use rune_kit::Kit;
use studio_formats::Filter;
use studio_formats::conditions::{Conditions, Line, List, choices};

use super::*;
use crate::draft::{Editor, inputs};
use crate::studio::{Counts, RuleSection, Studio};

const CELL: f32 = 64.0;

/// The rules of the editor with these conditions.
fn with(editor: &Editor, conditions: &Conditions) -> Editor {
    Editor {
        draft: conditions.apply(&editor.draft),
        ..editor.clone()
    }
}

/// The name of a choice below the title of its group.
fn choice_name(filter: &Filter) -> String {
    match filter {
        Filter::MoveType(t) => title(t),
        Filter::Cost(n) => format!("{} Stardust", count(*n as usize)),
        Filter::Distance(n) => format!("{n} km"),
        filter => filter.describe(),
    }
}

/// A key for the element of a choice, such as "generation-1".
pub fn choice_key(filter: &Filter) -> String {
    let text: String = filter
        .describe()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect();
    text.trim_matches('-').to_owned()
}

fn change(now: usize, next: usize) -> String {
    match next.cmp(&now) {
        std::cmp::Ordering::Equal => "0".into(),
        _ if next == 0 => "0 left".into(),
        std::cmp::Ordering::Greater => format!("+{}", count(next - now)),
        std::cmp::Ordering::Less => format!("−{}", count(now - next)),
    }
}

fn number(k: &Kit, s: String, current: bool) -> El {
    text(s)
        .font(sized(k.ty.mono, 12.0, None))
        .color(if current {
            k.c.text_base
        } else {
            k.c.text_muted
        })
}

/// The number of forms that stay.
pub fn stay(v: &V, size: f32) -> Option<El> {
    let (app, k) = (v.app, v.k);
    let counts = app.condition_counts.as_ref()?;
    let color = if counts.now == 0 {
        k.c.danger.fg
    } else if app.counts_are_current() {
        k.c.text_base
    } else {
        k.c.text_muted
    };
    Some(
        row()
            .gap(5.0)
            .items_center()
            .key("condition-count")
            .children([
                ts(k, count(counts.now), size, Some(SEMIBOLD)).color(color),
                note(k, format!("of {} forms stay", count(counts.all))),
            ]),
    )
}

/// The row of the overview that opens this section.
pub fn overview(v: &V) -> El {
    let k = v.k;
    let lines = Conditions::of(&v.app.editor.draft).lines();
    let texts: Vec<_> = lines.into_iter().map(|line| line.text).collect();
    let count = if texts.is_empty() {
        None
    } else {
        stay(v, 13.0)
    };
    rules::rule_row(
        k,
        "edit-conditions",
        "Conditions",
        RuleSection::Conditions,
        &texts,
        count,
    )
}

fn lines(v: &V, lines: Vec<Line>) -> El {
    let (app, k) = (v.app, v.k);
    let counts = app.condition_counts.as_ref();
    let rows = lines.into_iter().enumerate().map(|(i, line)| {
        let effect = counts.and_then(|c| Some(change(*c.without.get(i)?, c.now)));
        let next = with(&app.editor, &line.without);
        let mut words = vec![label(k, line.text.clone()).key("rule")];
        if line.fixed {
            words.push(note(k, "You can remove this rule, but not edit it here."));
        }
        center().key(format!("condition-{i}")).children([
            col().grow(1.0).shrink().gap(2.0).children(words),
            number(k, effect.unwrap_or_default(), app.counts_are_current()),
            button(k, &format!("condition-remove-{i}"), "×")
                .ghost()
                .on(edit(next))
                .label(format!("Remove {}", line.text)),
        ])
    });
    rules::panel(k).gap(4.0).py(6.0).children(rows)
}

fn cell(v: &V, conditions: &Conditions, list: List, choice: &Filter, next: Option<usize>) -> El {
    let (app, k) = (v.app, v.k);
    let on = match list {
        List::Only => conditions.only.contains(choice),
        List::Never => conditions.never.contains(choice),
    };
    let now = app.condition_counts.as_ref().map(|c| c.now);
    let effect = now.zip(next);
    let shown = match effect {
        // The mark stays beside the number, so an active cell also shows its effect.
        Some((now, next)) if on => format!("✓ {}", change(now, next)),
        Some((now, next)) => change(now, next),
        None if on => "✓".to_owned(),
        None => "…".to_owned(),
    };
    let (word, id) = match list {
        List::Only => ("Only", "only"),
        List::Never => ("No", "no"),
    };
    let spoken = match effect {
        Some((now, next)) if next != now => {
            let verb = if next > now { "enter" } else { "leave" };
            format!(", {} forms {verb}", count(now.abs_diff(next)))
        }
        _ => String::new(),
    };
    let color = if on {
        k.c.text_inverse
    } else if effect.is_some_and(|(now, next)| next == 0 && now > 0) {
        k.c.danger.fg
    } else if app.counts_are_current() && effect.is_some_and(|(now, next)| next != now) {
        k.c.text_base
    } else {
        k.c.text_muted
    };
    let next = with(&app.editor, &conditions.toggle(list, choice));
    let cell = row()
        .key(format!("{id}-{}", choice_key(choice)))
        .w(CELL)
        .h(26.0)
        .items_center()
        .justify_center()
        .radius(6.0)
        .border(1.0, k.c.border_muted)
        .fill(if on { k.c.bg_inverse } else { k.c.layer_01 })
        .role("checkbox")
        .checked(on)
        .label(format!("{word} {}{spoken}", choice.describe()))
        .focusable(true)
        .press_on_return()
        .on_press_tx(edit(next))
        .child(text(shown).font(sized(k.ty.mono, 12.0, None)).color(color));
    k.interactive(cell)
}

fn choice_rows(v: &V, conditions: &Conditions, choices: &[Filter]) -> El {
    let k = v.k;
    let counts = v.app.condition_counts.as_ref();
    let pressed = counts.filter(|c| c.pressed.len() == choices.len());
    let rows = choices.iter().enumerate().map(|(i, choice)| {
        let next = pressed.map(|c: &Counts| c.pressed[i]);
        center().gap(4.0).key(format!("choice-{i}")).children([
            ts(k, choice_name(choice), 13.0, None).grow(1.0).shrink(),
            cell(v, conditions, List::Only, choice, next.map(|n| n[0])),
            cell(v, conditions, List::Never, choice, next.map(|n| n[1])),
        ])
    });
    col()
        .w_full()
        .gap(4.0)
        .key("choices")
        .role("group")
        .label("Choices")
        .focus_group()
        .children(rows)
}

fn columns(k: &Kit) -> El {
    let title = |s: &str| row().w(CELL).justify_center().child(note(k, s));
    center()
        .gap(4.0)
        .children([spacer(), title("Only"), title("No")])
}

/// The choices of `group` in each list, for its closed row.
fn chosen(conditions: &Conditions, group: &[Filter]) -> String {
    let of = |word: &str, list: &[Filter]| {
        let n = group.iter().filter(|f| list.contains(f)).count();
        (n > 0).then(|| format!("{word} {n}"))
    };
    let parts = [of("Only", &conditions.only), of("No", &conditions.never)];
    parts
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("  ·  ")
}

pub fn conditions(v: &V) -> El {
    let (app, k) = (v.app, v.k);
    let conditions = Conditions::of(&inputs(&app.editor));
    let mut out = kids![];
    if let Some(stay) = stay(v, 17.0) {
        out.push(stay);
    }
    let rules = conditions.lines();
    if rules.is_empty() {
        out.push(note(
            k,
            "Press a number to add a rule. The number is the change in the forms that can enter.",
        ));
    } else {
        out.push(lines(v, rules));
    }
    let search = clearable(&app.condition_search, |s| &mut s.condition_search, |_| {})
        .placeholder("Find an attack, a group or 1-151")
        .label("Find a condition")
        .large();
    out.push(keyed(search.build(k), "condition-search"));
    out.push(columns(k));
    let shown = app.condition_choices();
    if !app.condition_search.text.trim().is_empty() {
        out.push(if shown.is_empty() {
            note(
                k,
                "No condition has this name. To exclude one Pokémon, use Bans.",
            )
            .role("status")
        } else {
            choice_rows(v, &conditions, &shown)
        });
        return col().w_full().gap(10.0).children(out);
    }
    for (i, (name, group)) in choices().iter().enumerate() {
        let open = app.condition_group == Some(i);
        let mut head = vec![
            note_at(k, if open { "⌄" } else { "›" }, 15.0).w(12.0),
            label(k, *name),
            spacer(),
        ];
        head.push(note(k, chosen(&conditions, group)));
        let toggle = move |s: &mut Studio, _: &mut Tx| {
            s.condition_group = (!open).then_some(i);
        };
        let head = table_row(
            k,
            false,
            true,
            toggle,
            None,
            vec![center().h(28.0).pr(8.0).children(head)],
        )
        .key(format!("condition-group-{i}"))
        .w_full()
        .radius(6.0)
        .expanded(open)
        .label(*name);
        out.push(line(k).key(format!("condition-line-{i}")));
        out.push(head);
        if open {
            out.push(choice_rows(v, &conditions, &shown));
        }
    }
    col().w_full().gap(6.0).children(out)
}
