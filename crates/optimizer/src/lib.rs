use serde::Serialize;
use std::collections::HashSet;
use studio_analysis::{Report, analyze, evaluate};
use studio_formats::{Draft, eligible};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Trial {
    pub id: String,
    pub action: String,
    pub draft: Draft,
    pub hard_pairs: usize,
    pub pairs: usize,
    pub pressure: f64,
    pub cycle_exposure: Option<f64>,
    pub improves_all: bool,
}

fn outside_counter(
    draft: &Draft,
    field: &HashSet<&str>,
    threat: &str,
) -> Result<Option<(String, String, String)>, String> {
    if draft.types.is_empty() {
        return Ok(None);
    }
    let mut open = draft.clone();
    open.types.clear();
    // Keep the exceptions that admitted the target. The field check below
    // removes all existing members from the outside candidates.
    let outside: Vec<_> = eligible(&open)?
        .into_iter()
        .filter(|id| !field.contains(id.as_str()))
        .collect();
    if outside.is_empty() {
        return Ok(None);
    }
    let step = outside.len().div_ceil(48);
    let mut pool: Vec<_> = outside.into_iter().step_by(step).collect();
    pool.push(threat.to_owned());
    let probe = evaluate(&open, Some(pool))?;
    let target = probe
        .rows
        .iter()
        .position(|r| r.id == threat)
        .ok_or("Missing target in counter search.")?;
    let best = probe
        .rows
        .iter()
        .enumerate()
        .filter(|(i, _)| probe.matrix[*i][target] > probe.matrix[target][*i])
        .max_by_key(|(i, _)| probe.matrix[*i][target]);
    Ok(best.and_then(|(_, r)| {
        r.types
            .first()
            .map(|ty| (r.id.clone(), r.name.clone(), ty.clone()))
    }))
}

fn candidates(draft: &Draft, report: &Report) -> Result<Vec<(String, String, Draft)>, String> {
    let mut edits = vec![];
    let field: HashSet<_> = report.rows.iter().map(|r| r.id.as_str()).collect();
    for threat in report
        .threats
        .iter()
        .filter(|t| !draft.is_exception(&t.id))
        .take(2)
    {
        let mut trial = draft.clone();
        trial.bans.push(threat.id.clone());
        let shadow = format!("{}_shadow", threat.id);
        let note = if field.contains(shadow.as_str()) && !draft.is_exception(&shadow) {
            " and its Shadow form"
        } else {
            ""
        };
        edits.push((
            format!("ban-{}", threat.id),
            format!("Ban {}{note}", threat.id),
            trial,
        ));
    }
    if let Some(ban) = draft.bans.first() {
        let mut trial = draft.clone();
        trial.bans.remove(0);
        edits.push(("unban".into(), format!("Remove the {ban} ban"), trial));
    }
    for (id, label, flag) in [
        ("shadows", "Shadows", draft.shadows),
        ("megas", "Megas", draft.megas),
    ] {
        let mut trial = draft.clone();
        if id == "shadows" {
            trial.shadows = !flag;
        } else {
            trial.megas = !flag;
        }
        let verb = if flag { "Ban" } else { "Allow" };
        edits.push((id.into(), format!("{verb} {label}"), trial));
    }
    if draft.types.len() > 1 {
        let mut trial = draft.clone();
        let ty = trial.types.remove(0);
        edits.push((
            "remove-type".into(),
            format!("Remove {ty} from allowed types"),
            trial,
        ));
    }
    if let Some((id, name, ty)) = outside_counter(draft, &field, &report.threats[0].id)? {
        let mut trial = draft.clone();
        trial.exceptions.push(id);
        edits.push((
            "exception".into(),
            format!("Admit {name} by exception"),
            trial,
        ));
        let mut trial = draft.clone();
        trial.types.push(ty.clone());
        edits.push(("add-type".into(), format!("Allow the {ty} type"), trial));
    }
    Ok(edits)
}

pub fn optimize(draft: &Draft) -> Result<Vec<Trial>, String> {
    let base = analyze(draft)?;
    let mut seen = HashSet::new();
    let mut ids = eligible(draft)?;
    ids.sort();
    seen.insert(ids);
    let mut trials = Vec::new();
    for (id, action, draft) in candidates(draft, &base)? {
        let mut ids = eligible(&draft)?;
        ids.sort();
        if ids.len() < 2 || !seen.insert(ids) {
            continue;
        }
        let report = analyze(&draft)?;
        trials.push(Trial {
            id,
            action,
            draft,
            hard_pairs: report.hard_pairs,
            pairs: report.pairs,
            pressure: report.threats[0].pressure,
            cycle_exposure: report.cycle_exposure,
            improves_all: report.hard_pairs * base.pairs < base.hard_pairs * report.pairs
                && report.threats[0].pressure < base.threats[0].pressure
                && report
                    .cycle_exposure
                    .zip(base.cycle_exposure)
                    .is_some_and(|(now, before)| now < before),
        });
    }
    trials.sort_by(|a, b| {
        (a.hard_pairs * b.pairs)
            .cmp(&(b.hard_pairs * a.pairs))
            .then_with(|| a.pressure.total_cmp(&b.pressure))
    });
    Ok(trials)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_pvprank_base_exception_keeps_the_shadow_threat_in_counter_trials() {
        let draft = studio_formats::import_pvprank(r#"{
            "league":1500,"levelCap":50,"allowedTypes":["ice"],"bannedTypes":["fighting"],
            "allowedSpecies":["primeape"],"bannedSpecies":[],"shadowAllowed":true,"megaAllowed":false
        }"#).unwrap();
        let report = analyze(&draft).unwrap();
        assert_eq!(report.threats[0].id, "primeape_shadow");
        let edits = candidates(&draft, &report).unwrap();
        assert!(edits.iter().any(|(id, _, _)| id == "exception"));
        assert!(
            !edits
                .iter()
                .any(|(id, _, _)| id.starts_with("ban-primeape"))
        );
    }

    #[test]
    fn an_exception_is_measured_against_the_full_field() {
        let draft = Draft::default();
        let trials = optimize(&draft).unwrap();
        let exception = trials.iter().find(|e| e.id == "exception").unwrap();
        assert_eq!(exception.draft.exceptions.len(), 1);
        assert!(!exception.improves_all);
        assert!(trials.iter().any(|t| t.id == "add-type" && t.improves_all));
        assert_eq!(exception.pairs, 335 * 334 / 2);
        let report = analyze(&exception.draft).unwrap();
        assert_eq!(exception.hard_pairs, report.hard_pairs);
        assert_eq!(exception.pressure, report.threats[0].pressure);
        assert_eq!(draft, Draft::default());
        assert!(
            trials
                .windows(2)
                .all(|p| p[0].hard_pairs * p[1].pairs <= p[1].hard_pairs * p[0].pairs)
        );
    }
}
