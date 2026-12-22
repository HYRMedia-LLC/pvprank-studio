//! The Publish tab: the PvPRank connection, the rule check, staging and publication.

use rune::{El, ScrollSpec, col, spacer};
use studio_exchange::publication::State as Remote;
use studio_formats::form_name;

use super::pvprank::team_summary;
use super::*;
use crate::draft::inputs;
use crate::studio::{Comparison, ExportKind, PublishAction, Run, Studio, compared};

fn visit(path: String) -> impl Fn(&mut Studio, &mut Tx) + 'static {
    move |s, tx| s.visit(&path, tx)
}

fn names(ids: &[String], word: fn(&str) -> String) -> String {
    ids.iter().map(|id| word(id)).collect::<Vec<_>>().join(", ")
}

fn account(r: &Remote) -> Option<&str> {
    match r {
        Remote::Connected { account }
        | Remote::Draft { account, .. }
        | Remote::Ranking { account, .. }
        | Remote::Review { account, .. }
        | Remote::Published { account, .. } => Some(account),
        Remote::Disconnected => None,
    }
}

fn format_id(r: &Remote) -> Option<&str> {
    match r {
        Remote::Draft { format_id, .. }
        | Remote::Ranking { format_id, .. }
        | Remote::Review { format_id, .. }
        | Remote::Published { format_id, .. } => Some(format_id),
        _ => None,
    }
}

fn review(v: &V, run: &Run, remote: &Remote) -> El {
    let k = v.k;
    let Remote::Review {
        set_id,
        snapshot,
        eligible,
        ..
    } = remote
    else {
        return col();
    };
    let Some(Comparison {
        differences,
        omitted,
        total,
        missing,
        comparable,
    }) = compared(run, remote)
    else {
        return col();
    };
    let mut out = vec![
        heading(k, "Official lead rankings"),
        note(
            k,
            format!(
                "Same {} eligible forms  ·  {} in Leads  ·  {}Snapshot {snapshot}",
                count(eligible.len()),
                count(total),
                if comparable {
                    format!("{} rank or moveset changes  ·  ", count(differences.len()))
                } else {
                    String::new()
                }
            ),
        )
        .max_lines(2)
        .selectable(true),
        note(
            k,
            if comparable {
                "Studio Leads → PvPRank Leads. Both use the same method, so the ranks are the same unless you fixed moves or the game data differs. Check the official result before publishing."
            } else {
                "Your rules are the same as a league or an official cup. PvPRank ranks a published format as a custom format, so its ranks differ from the Rankings tab. Check the official result before publishing."
            },
        )
        .max_lines(3),
        button(k, "open-official", "Preview official rankings").on(visit(format!("sets/{set_id}?category=leads"))),
    ];
    if !missing.is_empty() {
        out.push(
            note(
                k,
                format!(
                    "{} official {} not in the local run: {}. Run the local rankings again before you publish.",
                    count(missing.len()),
                    if missing.len() == 1 { "form is" } else { "forms are" },
                    names(&missing, form_name)
                ),
            )
            .role("alert")
            .color(k.c.danger.fg)
            .max_lines(4)
            .selectable(true),
        );
    }
    if !omitted.is_empty() {
        let label = format!(
            "{} eligible forms below the Leads cutoff",
            count(omitted.len())
        );
        out.push(labelled_area(
            k,
            "omitted",
            area(&v.app.omitted, |s| &mut s.omitted, 3, 5, None),
            &label,
        ));
    }
    if !differences.is_empty() {
        out.push(labelled_area(
            k,
            "rank-diff",
            area(&v.app.rank_diff, |s| &mut s.rank_diff, 5, 6, None),
            "Rank and move changes",
        ));
    }
    col().w_full().gap(8.0).children(out)
}

pub fn publish(v: &V, run: &Run) -> El {
    let (app, k) = (v.app, v.k);
    let p = &app.publication;
    let remote = &p.remote;
    let busy = p.busy;
    let proposal = p.proposal.as_ref();
    let draft = inputs(&app.editor);
    let current = app.saved.as_ref().is_some_and(|s| s.draft == draft);
    let ranked = run.draft.same_results(&draft);
    let valid = app.ready_to_publish();
    let connected = !matches!(remote, Remote::Disconnected);
    let action = |key: PublishAction, label: &str| {
        let name = match key {
            PublishAction::Status => "status",
            PublishAction::Stage => "stage",
            PublishAction::Publish => "publish",
            PublishAction::Disconnect => "disconnect",
        };
        button(k, &format!("pvprank-{name}"), label)
            .disabled(busy)
            .on(move |s, _| s.remote_action(key))
    };
    let text = |s: String| note(k, s).max_lines(4).selectable(true);
    let summary = |name: &str, values: &[String], word: fn(&str) -> String| {
        (!values.is_empty()).then(|| {
            let joined = names(values, word);
            let lines = joined.chars().count().div_ceil(50) + 1;
            note(k, format!("{name}   {joined}"))
                .max_lines(lines)
                .selectable(true)
        })
    };
    let mut head = vec![heading(k, "Publish to PvPRank"), spacer()];
    if let Some(account) = account(remote) {
        head.push(note(k, account.to_owned()).truncate().shrink());
    }
    let paired = connected || !p.code.is_empty();
    if paired {
        head.push(action(PublishAction::Disconnect, "Disconnect"));
    } else if p.blocked.is_none() {
        head.push(
            button(k, "connect-discord", "Sign in with Discord")
                .disabled(busy)
                .on(|s, _| s.connect()),
        );
    }
    let mut out = vec![center().children(head)];
    if busy {
        out.push(note(k, "Working…").role("status"));
    }
    if !p.error.is_empty() {
        out.push(
            note(k, p.error.clone())
                .role("alert")
                .color(k.c.danger.fg)
                .max_lines(5)
                .selectable(true),
        );
    }
    if let Some(reason) = &p.blocked {
        out.push(
            col().key("blocked").w_full().gap(8.0).children([
                label(k, "PvPRank cannot hold this cup"),
                text(reason.clone()).role("alert").max_lines(8),
                text(
                    "You can run the cup without PvPRank. The rulesheet gives the players all its rules in words."
                        .into(),
                ),
                center().children([
                    button(k, "blocked-rulesheet", "Export rulesheet")
                        .variant(ButtonVariant::Submit)
                        .disabled(app.exchanging)
                        .on(|s, _| s.export(ExportKind::Rulesheet)),
                    note(k, app.exchange.clone()).role("status").shrink(),
                ]),
            ]),
        );
    }
    if !p.code.is_empty() {
        out.push(col().w_full().gap(8.0).children([
            text("Enter this code in the PvPRank browser window. Approve Studio, then check your connection here.".into()),
            center().children([heading(k, p.code.clone()).selectable(true), action(PublishAction::Status, "Check connection")]),
        ]));
    } else if !connected && p.blocked.is_none() {
        out.push(text(
            "Sign in through your browser with a PvPRank Editor account. Access lasts 30 minutes for one new format. You can check rules offline."
                .into(),
        ));
    }
    if let Remote::Published { slug, .. } = remote {
        out.push(
            col().w_full().gap(8.0).children([
                heading(
                    k,
                    match &p.staged {
                        Some(staged) => format!("Published revision #{staged}"),
                        None => "Published revision".into(),
                    },
                ),
                text(format!("https://pvprank.win/f/{slug}")),
                button(k, "open-public", "Open public page")
                    .disabled(busy)
                    .on(visit(format!("f/{slug}"))),
            ]),
        );
    }
    if matches!(remote, Remote::Connected { .. }) && p.staged.is_some() {
        out.push(action(PublishAction::Status, "Check draft status"));
    }
    if let Some(id) = format_id(remote) {
        let mut row = vec![
            button(k, "open-destination", "Manage format on PvPRank")
                .disabled(busy)
                .on(visit(format!("formats/{id}"))),
        ];
        if !matches!(remote, Remote::Published { .. }) {
            row.push(action(PublishAction::Status, "Refresh status"));
        }
        out.push(center().children(row));
    }
    if let Some(staged) = &p.staged
        && (!current || app.saved.as_ref().is_none_or(|s| s.id != *staged))
    {
        out.push(text(format!(
            "Reopen revision #{staged} to continue. Disconnect to prepare another format."
        )));
    }
    if matches!(remote, Remote::Ranking { .. }) {
        out.push(text(
            "PvPRank is running the official rankings. The draft stays private. Refresh the status to review the result.".into(),
        ));
    }
    if let Remote::Draft { message, .. } = remote {
        out.push(text(message.clone()));
    }
    out.push(line(k));
    let mut local = vec![
        label(
            k,
            match (&app.saved, current) {
                (Some(saved), true) => format!("Local revision #{}", saved.id),
                _ => "Unsaved draft".into(),
            },
        ),
        spacer(),
    ];
    if proposal.is_none() && p.blocked.is_none() {
        local.push(
            button(k, "prepare", "Check rules")
                .disabled(busy)
                .on(|s, _| s.prepare()),
        );
    }
    out.push(center().children(local));
    let published = matches!(remote, Remote::Published { .. });
    if let Some(slug) = proposal.and_then(|p| p.slug.as_ref())
        && current
        && !published
    {
        out.push(text(format!(
            "Last published at https://pvprank.win/f/{slug}"
        )));
    }
    if p.blocked.is_none() {
        out.push(text(
        "Only the cup name, eligibility and roster rules go to PvPRank. Notes, history, simulation settings and local rankings stay on this device."
            .into(),
    ));
    }
    if let Some(proposal) = proposal {
        let (changes, accepted) = (proposal.changes, &proposal.draft);
        let mut card = vec![
            label(k, draft.name.clone()).font(sized(k.ty.small_medium, 14.0, Some(MEDIUM))),
            text(format!("{}  ·  Local simulation", scenario(&draft))),
            text(if draft.types.is_empty() {
                "All types".into()
            } else {
                format!("Allowed types   {}", names(&draft.types, title))
            }),
        ];
        card.extend(summary("Excluded types", &draft.excluded_types, title));
        card.extend(summary("Exceptions", &draft.exceptions, form_name));
        card.extend(summary("Banned", &draft.bans, form_name));
        let floor = draft
            .advanced
            .as_ref()
            .is_some_and(|a| a.stat_product_floor);
        card.push(text(
            [
                if draft.shadows {
                    "Shadows allowed"
                } else {
                    "No Shadows"
                },
                if draft.megas {
                    "Megas allowed"
                } else {
                    "No Megas"
                },
                if floor {
                    "League stat minimum"
                } else {
                    "Low stat product allowed"
                },
            ]
            .join("  ·  "),
        ));
        card.extend(team_summary(accepted).into_iter().map(text));
        if changes {
            card.push(
                note(k, "PvPRank requires these roster rules. Apply them to your draft before you save the revision.")
                    .color(k.c.warning.fg)
                    .max_lines(3),
            );
        }
        out.push(
            col()
                .w_full()
                .gap(7.0)
                .padding(12.0)
                .radius(8.0)
                .fill(k.c.layer_01)
                .children(card),
        );
        if !published {
            if changes {
                out.push(
                    button(k, "adopt", "Apply roster rules")
                        .disabled(busy)
                        .on(|s, _| s.adopt()),
                );
            } else if !current {
                out.push(
                    button(k, "save-for-publish", "Save revision locally")
                        .disabled(app.saving || busy)
                        .on(|s, _| s.save(false)),
                );
            } else if !ranked {
                out.push(text(
                    "Run the local rankings for this revision before staging.".into(),
                ));
            } else if valid && matches!(remote, Remote::Connected { .. } | Remote::Draft { .. }) {
                out.push(center().children([
                    action(PublishAction::Stage, "Stage private draft & rank"),
                    note(k, "Uses one ranking run from your quota."),
                ]));
            }
        }
    }
    if let Remote::Review {
        set_id, account, ..
    } = remote
        && valid
        && p.error.is_empty()
    {
        let slug = input(&app.slug, |s| &mut s.slug, Studio::slug_edited).disabled(busy);
        let mut section = vec![
            review(v, run, remote),
            labelled(k, "public-slug", slug, "Public URL ending"),
            text(format!("https://pvprank.win/f/{}", app.slug.text)),
        ];
        section.push(if p.confirming {
            col().w_full().gap(8.0).children([
                text(format!(
                    "Publish {} with ranking set {set_id} as {account}? Everyone will be able to view and download it.",
                    app.saved.as_ref().map_or_else(|| "this revision".into(), |s| format!("revision #{}", s.id))
                )),
                center().children([
                    action(PublishAction::Publish, "Confirm publication"),
                    button(k, "cancel-publication", "Cancel").disabled(busy).on(|s, _| s.confirm_publish(false)),
                ]),
            ])
        } else {
            button(k, "review-publication", "Review publication").disabled(busy || app.slug.text.is_empty()).on(|s, _| s.confirm_publish(true))
        });
        out.push(col().w_full().gap(10.0).children(section));
    }
    col()
        .key("publish")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .gap(12.0)
        .children(out)
}
