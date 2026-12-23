//! The team rules: limits, point costs and factions. Each rule is a sentence that opens in place.

use rune::{El, col, row, spacer};
use rune_kit::{ButtonVariant, Checkbox, ControlSize, NumberField, NumberFieldState, Switch};
use studio_formats::conditions::{find, find_forms};
use studio_formats::team::Team;
use studio_formats::{Filter, TeamRules, points, range};

use super::conditions::choice_key;
use super::*;
use crate::studio::{Amount, Range, RuleSection, Studio, TeamItem, by_id};

/// The most suggestions of each kind below the search.
const FOUND: usize = 4;

/// The row of the overview that opens this section.
pub fn overview(v: &V) -> El {
    let k = v.k;
    let draft = &v.app.editor.draft;
    let mut lines = Team::Six.rules(draft).describe();
    let three = Team::Three.rules(draft).describe();
    lines.extend(three.into_iter().map(|line| format!("In battle: {line}")));
    let row = rules::rule_row(
        k,
        "edit-team",
        "Team rules",
        RuleSection::Team,
        &lines,
        None,
    );
    let mut problems = vec![];
    let surveys = v.app.team.surveys.iter().flatten();
    for (team, survey) in [Team::Six, Team::Three].into_iter().zip(surveys) {
        // The three are a part of the six.
        if team == Team::Six || problems.is_empty() {
            problems.extend(survey.problems.iter().cloned());
        }
        let limits = team.rules(draft).limits;
        let empty = limits.iter().zip(&survey.limits).filter(|(limit, forms)| {
            **forms == 0 && limit.min.is_none() && !switched_off(draft, limit)
        });
        problems.extend(empty.map(|(limit, _)| {
            let pool = limit.name.clone();
            let pool = pool.unwrap_or_else(|| limit.filter.describe());
            format!("{pool}: this cup has no such Pokémon.")
        }));
    }
    if problems.is_empty() {
        return row;
    }
    col().w_full().children([row, problem_list(k, &problems)])
}

/// Whether a switch of the cup explains that `limit` counts no Pokémon.
fn switched_off(draft: &Draft, limit: &studio_formats::Limit) -> bool {
    let off = |f: &Filter| match f {
        Filter::Tag(tag) if tag == "mega" => !draft.megas,
        Filter::Tag(tag) if tag == "shadow" => !draft.shadows,
        _ => false,
    };
    limit
        .filter
        .alternatives()
        .unwrap_or_default()
        .iter()
        .any(off)
}

fn problem_list(k: &Kit, problems: &[String]) -> El {
    let rows = problems.iter().enumerate().map(|(i, text)| {
        ts(k, format!("⚠  {text}"), 12.0, None)
            .key(format!("team-problem-{i}"))
            .color(k.c.warning.fg)
    });
    col().w_full().gap(4.0).role("status").children(rows)
}

fn toggle(v: &V, key: &str, label: &str, on: bool, set: fn(&mut TeamRules, bool)) -> El {
    keyed(
        Switch::new(on)
            .control_size(ControlSize::Mini)
            .on_toggle(move |s: &mut Studio| s.edit_team(|rules| set(rules, !on)))
            .label(label)
            .build(v.k),
        key.to_owned(),
    )
}

fn amount(v: &V, key: &str, state: &NumberFieldState, amount: Amount, label: &str) -> El {
    let access: fn(&mut Studio) -> &mut NumberFieldState = match amount {
        Amount::Budget => |s| &mut s.team.budget,
        Amount::Others => |s| &mut s.team.others,
        Amount::Cost => |s| &mut s.team.cost,
    };
    let field = NumberField::new(state)
        .min(0.0)
        .max(1000.0)
        .decimals(2)
        .allow_empty(false)
        .stepper(true)
        .width(Some(88.0))
        .label(label)
        .on_edit(access)
        .on_commit(move |s: &mut Studio, value| s.set_amount(amount, value));
    keyed(field.build(v.k), key.to_owned())
}

/// A rule in words, with its count and its remove button. A press opens or closes its editor.
/// `empty` marks a rule that counts no Pokémon of the cup.
fn sentence(v: &V, key: &str, item: TeamItem, words: String, detail: String, empty: bool) -> El {
    let (app, k) = (v.app, v.k);
    let open = app.team.open == Some(item);
    let below = note(k, detail.clone()).max_lines(2);
    let below = if empty {
        below.color(k.c.warning.fg)
    } else {
        below
    };
    let texts = col().grow(1.0).shrink().min_w(0.0).gap(2.0);
    let texts = texts.children([label(k, words.clone()), below]);
    let press = move |s: &mut Studio, _: &mut Tx| s.open_team_item((!open).then_some(item));
    let mark = note_at(k, if open { "⌄" } else { "›" }, 15.0).w(12.0);
    center().key(format!("{key}-row")).children([
        table_row(
            k,
            false,
            true,
            press,
            None,
            vec![center().py(4.0).children([mark, texts])],
        )
        .key(key.to_owned())
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .radius(6.0)
        .expanded(open)
        .label(format!("{words}, {detail}")),
        button(k, &format!("{key}-remove"), "×")
            .ghost()
            .on(move |s, _| s.remove_team_item(item))
            .label(format!("Remove {words}")),
    ])
}

/// The choices of the open limit or cost. A press removes one.
fn chips(v: &V, filter: &Filter) -> El {
    let k = v.k;
    let Some(choices) = filter.alternatives() else {
        return note(
            k,
            "This filter comes from an import. You can remove it, but not edit it here.",
        );
    };
    let chip = |choice: &Filter| {
        let words = choice.describe();
        let gone = choice.clone();
        button(
            k,
            &format!("chip-{}", choice_key(choice)),
            format!("{words}  ×"),
        )
        .variant(ButtonVariant::Outline)
        .size(ControlSize::Small)
        .on(move |s, _| s.remove_team_choice(&gone))
        .label(format!("Remove {words}"))
    };
    row()
        .w_full()
        .gap(6.0)
        .flex_wrap()
        .children(choices.iter().map(chip))
}

/// The choices that match the search. A type or a group comes before Pokémon and attacks.
fn suggestions(v: &V) -> Vec<(String, Vec<Filter>)> {
    let app = v.app;
    let text = app.team.search.text.trim();
    let there = app.team_filter();
    let there = there.as_ref().and_then(Filter::alternatives).unwrap_or(&[]);
    if text.is_empty() {
        return vec![];
    }
    if app.team_search_is_list() {
        let (choices, _) = app.team.listed();
        return match &choices[..] {
            [] => vec![],
            [one] => vec![(one.describe(), choices)],
            _ => vec![(format!("{} Pokémon and groups", choices.len()), choices)],
        };
    }
    let query = text.to_lowercase();
    // The closest match has the text at its start.
    let starts = |f: &Filter| {
        let words = f.describe().to_lowercase();
        let attack = matches!(f, Filter::Move(_));
        words
            .trim_start_matches("pokémon with ")
            .starts_with(&query)
            .then_some(attack)
    };
    let found = find(text);
    let of = |kind| found.iter().filter(move |f| starts(f) == kind).cloned();
    let pokemon = super::quick_add::matching(app, text);
    let pokemon = pokemon.iter().map(|p| by_id(p.id.clone()));
    // A short text is more often the start of a name than of "Shadow" or "Mega".
    let (first, last) = match find_forms(text) {
        forms if query.len() > 2 => (forms, vec![]),
        forms => (vec![], forms),
    };
    let all = first.into_iter().chain(of(Some(false)).take(FOUND));
    let all = all.chain(pokemon.take(FOUND)).chain(last);
    let all = all.chain(of(Some(true)).chain(of(None)).take(FOUND));
    all.filter(|f| !there.contains(f))
        .map(|f| (f.describe(), vec![f]))
        .collect()
}

fn search(v: &V, prompt: &str) -> Vec<El> {
    let (app, k) = (v.app, v.k);
    let found = suggestions(v);
    let total = found.len();
    let index = app.team.index.min(total.saturating_sub(1));
    let mut field = clearable(
        &app.team.search,
        |s| &mut s.team.search,
        |s| s.team.index = 0,
    )
    .placeholder("Add a Pokémon, a type or a group")
    .label(prompt)
    .on_input_paste(|s: &mut Studio, content, _| s.paste_team_choices(content.text()));
    if let Some((_, choices)) = found.get(index) {
        let choices = choices.clone();
        field = field.on_submit(move |s: &mut Studio, _| s.add_team_choices(&choices));
    }
    let mut field = col().w_full().child(keyed(field.build(k), "team-search"));
    if total > 0 {
        field = field.on_key_preview(move |s: &mut Studio, ev, tx| {
            if keys("down", ev, tx) {
                s.team.index = (index + 1) % total;
            } else if keys("up", ev, tx) {
                s.team.index = (index + total - 1) % total;
            } else {
                return false;
            }
            true
        });
    }
    let mut out = vec![field];
    let text = &app.team.search.text;
    if app.team_search_is_list() {
        let unknown = app.team.listed().1;
        if !unknown.is_empty() {
            out.push(note(k, format!("No match: {}", unknown.join(", "))).role("status"));
        }
    } else if total == 0 && !text.trim().is_empty() {
        out.push(note(k, "No match").role("status"));
    }
    let rows = found.into_iter().enumerate().map(|(i, (words, choices))| {
        let key = match &choices[..] {
            [one] => format!("team-add-{}", choice_key(one)),
            _ => "team-add-list".into(),
        };
        let press = move |s: &mut Studio, _: &mut Tx| s.add_team_choices(&choices);
        table_row(
            k,
            i == index,
            true,
            press,
            None,
            vec![ts(k, words.clone(), 13.0, None).truncate()],
        )
        .key(key)
        .w_full()
        .padding(6.0)
        .radius(6.0)
        .label(format!("Add {words}"))
    });
    if rows.len() > 0 {
        out.push(col().w_full().children(rows));
    }
    out
}

fn name_field(v: &V, label: &'static str) -> El {
    let name = input(
        &v.app.team.name,
        |s| &mut s.team.name,
        Studio::team_item_renamed,
    );
    labelled(v.k, "team-name", name, label)
}

/// The editor of a rule, below its sentence.
fn opened(v: &V, children: Vec<El>) -> El {
    col()
        .key("team-editor")
        .w_full()
        .gap(10.0)
        .padding(12.0)
        .radius(8.0)
        .border(1.0, v.k.c.border_muted)
        .children(children)
}

fn limit_range(v: &V, i: usize, rules: &TeamRules) -> El {
    let k = v.k;
    let size = v.app.team.team.size();
    let limit = &rules.limits[i];
    let now = Range::of(limit);
    let names = Range::ALL.map(|(name, _)| name);
    let current = Range::ALL.iter().find(|(_, r)| *r == now).map(|(n, _)| *n);
    let pick = select(v, "limit-range", &names, current, move |s, name, _| {
        if let Some((_, range)) = Range::ALL.iter().find(|(n, _)| *n == name) {
            s.edit_team(|rules| range.set(&mut rules.limits[i], size));
        }
    });
    let number = |key: &'static str, label: &'static str, from: u8, to: u8, n: u8, low: bool| {
        let options: Vec<String> = (from..=to).map(|n| n.to_string()).collect();
        let options: Vec<&str> = options.iter().map(String::as_str).collect();
        let pick = select(v, key, &options, Some(&n.to_string()), move |s, n, _| {
            let n = n.parse().ok();
            s.edit_team(|rules| {
                let limit = &mut rules.limits[i];
                match now {
                    Range::AtMost => limit.max = n,
                    Range::AtLeast => limit.min = n,
                    Range::Exactly => (limit.min, limit.max) = (n, n),
                    Range::Between if low => limit.min = n,
                    Range::Between => limit.max = n,
                }
            });
        });
        keyed(build_select(v, pick), key).label(label)
    };
    let (min, max) = (limit.min.unwrap_or(1), limit.max.unwrap_or(size));
    let mut out = kids![keyed(build_select(v, pick), "limit-range").label("How the limit counts")];
    match now {
        Range::AtMost => out.push(number("limit-number", "Number", 0, size, max, false)),
        Range::AtLeast | Range::Exactly => {
            out.push(number("limit-number", "Number", 1, size, min, true));
        }
        Range::Between => {
            out.push(number("limit-low", "Lowest number", 1, max - 1, min, true));
            out.push(note(k, "and"));
            out.push(number(
                "limit-high",
                "Highest number",
                min + 1,
                size,
                max,
                false,
            ));
        }
    }
    center().gap(6.0).children(out)
}

/// The number of forms in a rule, with a mark until the count is known.
fn forms_of(n: Option<usize>) -> String {
    match n {
        None => "… forms".into(),
        Some(0) => "No Pokémon in this cup".into(),
        Some(1) => "1 form".into(),
        Some(n) => format!("{} forms", count(n)),
    }
}

fn limits(v: &V, rules: &TeamRules) -> El {
    let app = v.app;
    let survey = app.team.survey();
    let end = rules.limits.len();
    let mut out = vec![head(
        v,
        "Limits",
        Some(("limit-add", "Add a limit", TeamItem::Limit(end))),
    )];
    for (i, limit) in rules.limits.iter().enumerate() {
        let item = TeamItem::Limit(i);
        let pool = limit.filter.describe();
        let words = format!(
            "{}: {}",
            limit.name.as_ref().unwrap_or(&pool),
            range(limit.min, limit.max)
        );
        let forms = survey.and_then(|s| s.limits.get(i));
        let mut detail = forms_of(forms.copied());
        if limit.name.as_ref().is_some_and(|name| *name != pool) {
            detail = format!("{pool}  ·  {detail}");
        }
        let empty = forms == Some(&0) && !switched_off(&app.editor.draft, limit);
        out.push(sentence(
            v,
            &format!("limit-{i}"),
            item,
            words,
            detail,
            empty,
        ));
        if app.team.open == Some(item) {
            let mut body = vec![limit_range(v, i, rules), chips(v, &limit.filter)];
            if limit.filter.alternatives().is_some() {
                body.extend(search(v, "Add to this limit"));
            }
            body.push(name_field(v, "Name (optional)"));
            out.push(opened(v, body));
        }
    }
    if app.team.open == Some(TeamItem::Limit(end)) {
        out.push(opened(
            v,
            search(v, "Which Pokémon does the new limit count?"),
        ));
    }
    section(v, out)
}

fn costs(v: &V, rules: &TeamRules) -> El {
    let (app, k) = (v.app, v.k);
    let team = &app.team;
    if rules.budget.is_none() && rules.points.is_empty() {
        let start = button(k, "points-start", "Set a budget")
            .variant(ButtonVariant::Outline)
            .size(ControlSize::Small)
            .on(|s, _| s.start_points());
        let head = center().children([label(k, "Points"), spacer(), start]);
        return section(v, vec![head]);
    }
    let end = rules.points.len();
    let survey = team.survey();
    let mut out = vec![
        head(
            v,
            "Points",
            Some(("cost-add", "Add a cost", TeamItem::Cost(end))),
        ),
        center().children([
            note(k, "A team can cost"),
            amount(v, "budget", &team.budget, Amount::Budget, "Budget"),
            spacer(),
            button(k, "points-remove", "×")
                .ghost()
                .on(|s, _| s.remove_points())
                .label("Remove all points"),
        ]),
    ];
    for (i, tier) in rules.points.iter().enumerate() {
        let item = TeamItem::Cost(i);
        let words = format!("{}: {}", points(tier.cost), tier.filter.describe());
        let forms = survey.and_then(|s| s.points.get(i)).copied();
        let mut detail = vec![forms_of(forms)];
        let most = rules.most(tier.cost, team.team.size());
        if let Some(n) = most.filter(|_| forms != Some(0)) {
            detail.push(format!("{n} per team"));
        }
        out.push(sentence(
            v,
            &format!("cost-{i}"),
            item,
            words,
            detail.join("  ·  "),
            forms == Some(0),
        ));
        if team.open == Some(item) {
            let mut body = vec![
                center().children([
                    note(k, "Each one costs"),
                    amount(v, "cost", &team.cost, Amount::Cost, "Cost"),
                ]),
                chips(v, &tier.filter),
            ];
            if tier.filter.alternatives().is_some() {
                body.extend(search(v, "Add to this cost"));
            }
            out.push(opened(v, body));
        }
    }
    if team.open == Some(TeamItem::Cost(end)) {
        out.push(opened(v, search(v, "Which Pokémon have the new cost?")));
    }
    let others = forms_of(survey.map(|s| s.others));
    let each = if rules.points.is_empty() {
        "Each Pokémon costs"
    } else {
        "Each other Pokémon costs"
    };
    out.push(
        center().children([
            col()
                .grow(1.0)
                .shrink()
                .gap(2.0)
                .children([note(k, each), note(k, others)]),
            amount(
                v,
                "others",
                &team.others,
                Amount::Others,
                "Cost of each other Pokémon",
            ),
        ]),
    );
    if rules.budget_is_idle(team.team.size()) {
        let text = "Each team fits this budget. Add a cost or set a lower budget.";
        out.push(note(k, text).key("budget-idle"));
    }
    section(v, out)
}

fn factions(v: &V, rules: &TeamRules) -> El {
    let (app, k) = (v.app, v.k);
    let end = rules.factions.len();
    let add = Some(("faction-add", "Add a faction", TeamItem::Faction(end)));
    let mut out = vec![head(v, "Factions", add)];
    let open = app.team.open;
    let types_of = |i: usize| {
        let chosen = rules.factions.get(i).cloned().unwrap_or_default();
        let all = types();
        let rows = all.chunks(2).enumerate().map(|(n, pair)| {
            row()
                .key(format!("faction-types-{n}"))
                .w_full()
                .children(pair.iter().map(|(ty, _)| {
                    let name = ty.clone();
                    let check = Checkbox::new(chosen.contains(ty))
                        .on_toggle(move |s: &mut Studio| s.toggle_faction_type(i, &name))
                        .label(title(ty))
                        .build(k);
                    keyed(check, format!("faction-{ty}")).w_frac(0.5).h(28.0)
                }))
        });
        col().w_full().children(rows)
    };
    for (i, chosen) in rules.factions.iter().enumerate() {
        let item = TeamItem::Faction(i);
        let name = rules.faction_names.get(i).cloned();
        let name = name.unwrap_or_else(|| format!("Faction {}", i + 1));
        let detail = chosen
            .iter()
            .map(|t| title(t))
            .collect::<Vec<_>>()
            .join(", ");
        out.push(sentence(
            v,
            &format!("faction-{i}"),
            item,
            name,
            detail,
            false,
        ));
        if open == Some(item) {
            out.push(opened(
                v,
                vec![types_of(i), name_field(v, "Name (optional)")],
            ));
        }
    }
    if open == Some(TeamItem::Faction(end)) {
        out.push(opened(
            v,
            vec![note(k, "Select the types of the faction."), types_of(end)],
        ));
    }
    if end > 0 {
        out.push(note(
            k,
            "Each Pokémon of a team must have a type of the same faction.",
        ));
    }
    section(v, out)
}

fn head(v: &V, name: &str, add: Option<(&'static str, &'static str, TeamItem)>) -> El {
    let k = v.k;
    let mut out = vec![label(k, name), spacer()];
    if let Some((key, words, item)) = add {
        out.push(
            button(k, key, words)
                .variant(ButtonVariant::Outline)
                .size(ControlSize::Small)
                .on(move |s, tx| {
                    s.open_team_item(Some(item));
                    tx.focus("team-search", false);
                }),
        );
    }
    center().min_h(28.0).children(out)
}

fn section(v: &V, children: Vec<El>) -> El {
    rules::panel(v.k).gap(6.0).children(children)
}

pub fn team_rules(v: &V) -> El {
    let (app, k) = (v.app, v.k);
    let rules = app.team_rules();
    let teams = [Team::Six, Team::Three];
    let scope = segmented(
        &["Six registered", "Three in battle"],
        teams.iter().position(|t| *t == app.team.team),
        "Team",
        move |s, i, _| s.pick_team(teams[i]),
    )
    .fit()
    .build(k);
    let mut out = kids![keyed(scope, "team-scope")];
    if let Some(survey) = app.team.survey().filter(|s| !s.problems.is_empty()) {
        out.push(problem_list(k, &survey.problems));
    }
    out.push(section(
        v,
        vec![
            toggle(
                v,
                "unique-dex",
                "Each species one time",
                rules.unique_dex,
                |r, on| {
                    r.unique_dex = on;
                },
            ),
            toggle(
                v,
                "no-shared-types",
                "No shared types",
                rules.no_shared_types,
                |r, on| {
                    r.no_shared_types = on;
                },
            ),
        ],
    ));
    out.push(limits(v, &rules));
    out.push(costs(v, &rules));
    out.push(factions(v, &rules));
    col().w_full().gap(12.0).children(out)
}
