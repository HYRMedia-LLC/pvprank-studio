//! Compares the messages about team rules with each possible team of small random cups.

mod support;

use pvpoke_rust::teamrules::{Species, group_key, parse_json};
use serde_json::{Value, json};
use studio_formats::{Draft, Part, check_roster, eligible, snapshot, team::problems};
use support::{Random, check};

const TYPES: [&str; 9] = [
    "fire", "fighting", "water", "dark", "flying", "psychic", "fairy", "ghost", "steel",
];

impl Random {
    fn filter(&mut self, ids: &[String]) -> Value {
        match self.below(4) {
            0 => json!({"type": TYPES[self.below(9)]}),
            1 => json!({"form": ids[self.below(ids.len())]}),
            2 => json!({"tag": "shadow"}),
            _ => {
                json!({"or": [{"type": TYPES[self.below(4)]}, {"type": TYPES[4 + self.below(5)]}]})
            }
        }
    }

    /// One rule for a team of `size`, and in some cups the rule for species.
    fn rules(&mut self, size: usize, ids: &[String]) -> Value {
        let mut rules = match self.below(6) {
            0 => json!({"uniqueDex": true}),
            1 => return json!({"noSharedTypes": true}),
            2 => json!({"limits": [{"min": 1 + self.below(size), "filter": self.filter(ids)}]}),
            3 => json!({"limits": [{"max": self.below(size), "filter": self.filter(ids)}]}),
            4 => json!({"factions": [
                [TYPES[self.below(3)], TYPES[3 + self.below(3)], TYPES[6 + self.below(3)]],
                [TYPES[self.below(4)], TYPES[4 + self.below(5)]]
            ]}),
            _ => json!({"budget": size + self.below(size * 2), "floor": self.below(3), "points": [
                {"cost": 1 + self.below(5), "filter": self.filter(ids)},
                {"cost": 1 + self.below(5), "filter": self.filter(ids)}
            ]}),
        };
        if self.below(3) == 0 {
            rules["uniqueDex"] = json!(true);
        }
        rules
    }
}

/// Each set of `size` positions below `n`, with one bit for each position.
fn sets(n: usize, size: u32) -> impl Iterator<Item = u32> {
    (0..1u32 << n).filter(move |set| set.count_ones() == size)
}

fn members(set: u32) -> Vec<usize> {
    (0..32).filter(|i| set & 1 << i != 0).collect()
}

#[test]
fn the_messages_agree_with_each_possible_team() {
    let open = Draft {
        types: vec![],
        shadows: true,
        ..Draft::default()
    };
    let all = eligible(&open).unwrap();
    let mut random = Random::new(4242);
    let (mut possible, mut impossible) = (0, 0);
    // A cup with fewer than six forms cannot fill a team.
    for size in [8; 40].into_iter().chain((3..=7).cycle().take(25)) {
        let mut ids: Vec<String> = vec![];
        while ids.len() < size {
            let id = &all[random.below(all.len())];
            let shadow = format!("{id}_shadow");
            for id in [id, &shadow] {
                if ids.len() < size && all.contains(id) && !ids.contains(id) {
                    ids.push(id.clone());
                }
            }
        }
        let forms: Vec<_> = ids.iter().map(|id| json!({"form": id})).collect();
        for (size, key) in [(6, "roster"), (3, "selected")] {
            let rules = match ids.len() {
                // These cups have no team rules in a third of the cases.
                3..=7 if random.below(3) == 0 => json!({}),
                _ => random.rules(size, &ids),
            };
            let mut draft = open.clone();
            draft.advanced =
                serde_json::from_value(json!({"eligibility": {"or": forms}, key: rules})).unwrap();
            let field = eligible(&draft).unwrap();
            let named = |set| members(set).iter().map(|i| field[*i].clone()).collect();
            let legal: Vec<u32> = sets(field.len(), size as u32)
                .filter(|set| {
                    let team: Vec<String> = named(*set);
                    let (six, three) = if size == 6 {
                        (team, vec![])
                    } else {
                        let others = field.iter().filter(|id| !team.contains(id)).take(3);
                        (team.iter().chain(others).cloned().collect(), team)
                    };
                    check_roster(&draft, &six, &three).unwrap().legal
                })
                .collect();
            let problems = problems(&draft, &field).unwrap();
            assert_eq!(
                legal.is_empty(),
                !problems.is_empty(),
                "{rules} {field:?} {problems:?}"
            );
            if legal.is_empty() {
                impossible += 1;
            } else {
                possible += 1;
            }
            let part = Part::new(&draft, &field).unwrap();
            for core in (1..=3).flat_map(|n| sets(field.len(), n)) {
                let can = legal.iter().any(|team| team & core == core);
                let core = members(core);
                let broken = part.broken(&core);
                assert_eq!(
                    can,
                    broken.is_none(),
                    "{rules} {field:?} {core:?} {broken:?}"
                );
            }
        }
    }
    assert!(possible > 12 && impossible > 12);
}

/// Costs in tenths make sums that a binary number cannot hold, such as 0.1 + 0.1 + 0.4.
#[test]
fn the_check_of_a_team_agrees_with_whole_numbers_and_ignores_a_bad_selection() {
    let ids = [
        "machamp",
        "medicham",
        "hypno",
        "umbreon",
        "azumarill",
        "skarmory",
    ]
    .map(String::from);
    let of_type = |kind| match kind {
        "fighting" | "psychic" => 2,
        "dark" | "water" | "fairy" | "flying" | "steel" => 1,
        _ => 0,
    };
    check(60, |random| {
        let costs = [0; 6].map(|_| random.below(30));
        let sum: usize = costs.iter().sum();
        let budget = (sum + 1).saturating_sub(random.below(3)).max(1);
        let kind = TYPES[random.below(TYPES.len())];
        let min = random.below(4);
        let max = min + random.below(4);
        let points = ids
            .iter()
            .zip(costs)
            .map(|(id, cost)| json!({"cost": cost as f64 / 10.0, "filter": {"baseForm": id}}));
        let rules = json!({"budget": budget as f64 / 10.0, "points": Value::from_iter(points),
            "limits": [{"min": min, "max": max, "filter": {"type": kind}}]});
        let draft = Draft {
            types: vec![],
            advanced: serde_json::from_value(json!({"roster": rules})).unwrap(),
            ..Draft::default()
        };
        let team = check_roster(&draft, &ids, &[]).unwrap();
        assert_eq!(team.points, sum as f64 / 10.0, "{rules}");
        let says = |words: &str| team.violations.iter().any(|v| v.contains(words));
        assert_eq!(says("budget"), sum > budget, "{rules} {team:?}");
        let in_range = (min..=max).contains(&of_type(kind));
        assert_eq!(says("-type Pokémon"), !in_range, "{rules} {team:?}");
        assert!(!says("{"), "{team:?}");
        assert_eq!(team.legal, team.violations.is_empty());

        let mut selected = vec![ids[0].clone(); 1 + random.below(3)];
        if random.below(2) == 0 {
            selected[0] = "missing".into();
        }
        let both = check_roster(&draft, &ids, &selected).unwrap();
        assert!(!both.legal);
        assert_eq!(both.points, team.points);
        assert!(both.violations.starts_with(&team.violations), "{both:?}");
        assert!(both.violations.len() > team.violations.len(), "{both:?}");
    });
}

/// Whether each Pokémon can join the team in order, with the check of the engine for one pick.
fn joins(rules: &Value, ids: &[String]) -> bool {
    let gm = snapshot().unwrap();
    let cup = json!({"teamRules": rules}).to_string();
    let rules = parse_json("mine", cup.as_bytes()).unwrap();
    let mut team = vec![];
    ids.iter().all(|id| {
        let data = gm.pokemon_by_id(id).unwrap();
        let pick = rules.entry(&Species {
            id,
            group: group_key(data.dex, "", "", id),
            dex: data.dex,
            types: data.types.iter().map(|t| t.as_str()).collect(),
            tags: &data.tags,
        });
        let open = rules.check(&team, &pick, 6).is_none();
        team.push(pick);
        open
    })
}

fn draft(roster: &Value) -> Draft {
    Draft {
        types: vec![],
        megas: true,
        advanced: serde_json::from_value(json!({"roster": roster})).unwrap(),
        ..Draft::default()
    }
}

/// Studio checks a full team and reports each broken rule. The engine checks one pick at a time. For the
/// rules that both have, they permit the same teams.
#[test]
fn a_full_team_is_legal_when_each_pick_can_join_in_the_engine() {
    let forms = [
        "charizard",
        "charizard_shadow",
        "charizard_mega_x",
        "gyarados",
        "gyarados_mega",
        "swampert",
        "swampert_shadow",
        "machamp_shadow",
        "azumarill",
        "skarmory",
        "umbreon",
        "medicham",
    ];
    let seen = std::cell::Cell::new([0; 2]);
    check(400, |random| {
        // The same group for Studio and for the engine.
        let group = |random: &mut Random| {
            let (ours, theirs, values) = match random.below(3) {
                0 => ("type", "type", [0; 3].map(|_| TYPES[random.below(9)])),
                1 => ("baseForm", "id", [0; 3].map(|_| forms[random.below(12)])),
                _ => ("tag", "tag", ["shadow", "mega", "starter"]),
            };
            let values = &values[..1 + random.below(3)];
            let any: Vec<_> = values.iter().map(|v| json!({ours: v})).collect();
            let pool = json!([{"filterType": theirs, "values": values}]);
            (json!({"or": any}), pool)
        };
        let megas = random.below(4);
        let mut ours =
            json!({"uniqueDex": true, "limits": [{"max": megas, "filter": {"tag": "mega"}}]});
        let mut theirs = json!({"maxMegas": megas});
        if random.below(2) == 0 {
            let (filter, pool) = group(random);
            let min = random.below(2);
            let max = min + 1 + random.below(5);
            let limit = json!({"min": min, "max": max, "filter": filter});
            ours["limits"].as_array_mut().unwrap().push(limit);
            theirs["limits"] = json!([{"name": "A", "min": min, "max": max, "pool": pool}]);
        }
        if random.below(2) == 0 {
            // Tenths, and no cost below the floor.
            let tenths = |n: usize| n as f64 / 10.0;
            let floor = random.below(5);
            let budget = tenths(6 * floor + 1 + random.below(60));
            let floor_cost = tenths(floor);
            let (mut points, mut costs) = (vec![], vec![]);
            for _ in 0..3 {
                let (filter, pool) = group(random);
                let cost = tenths(floor + random.below(12));
                points.push(json!({"cost": cost, "filter": filter}));
                costs.push(json!({"points": cost, "pool": pool}));
            }
            ours["budget"] = json!(budget);
            ours["floor"] = json!(floor_cost);
            ours["points"] = json!(points);
            theirs["points"] = json!({"budget": budget, "floor": floor_cost, "costs": costs});
        }
        if random.below(6) == 0 {
            let types =
                [0, 3].map(|at| [TYPES[at], TYPES[at + 1], TYPES[at + 2 + random.below(4)]]);
            ours["factions"] = json!(types);
            let pool = types.map(|t| json!({"pool": [{"filterType": "type", "values": t}]}));
            theirs["factions"] = json!(pool);
        }
        if random.below(8) == 0 {
            ours["noSharedTypes"] = json!(true);
            theirs["uniqueTypes"] = json!(true);
        }
        let mut left = forms.to_vec();
        // Most teams have no second form of a species.
        if random.below(8) > 0 {
            left.retain(|id| {
                !["charizard", "charizard_shadow", "gyarados", "swampert"].contains(id)
            });
        }
        let ids: Vec<String> = (0..6)
            .map(|_| left.remove(random.below(left.len())).into())
            .collect();
        let result = check_roster(&draft(&ours), &ids, &[]).unwrap();
        assert_eq!(
            result.legal,
            joins(&theirs, &ids),
            "{ours} {theirs} {ids:?} {result:?}"
        );
        let mut count = seen.get();
        count[usize::from(result.legal)] += 1;
        seen.set(count);
    });
    let [illegal, legal] = seen.get();
    assert!(illegal > 60 && legal > 60, "{illegal} {legal}");
}

/// The one intended difference. The engine keeps the floor points for each empty place, also when a later
/// pick costs less. Studio adds the costs of the full team.
#[test]
fn a_cost_below_the_floor_counts_for_the_full_team_only() {
    let ids = [
        "medicham",
        "azumarill",
        "skarmory",
        "umbreon",
        "swampert",
        "charizard",
    ];
    let ids = ids.map(String::from);
    let free = &ids[1..];
    let filters: Vec<_> = free.iter().map(|id| json!({"baseForm": id})).collect();
    let ours = json!({"budget": 6, "floor": 2, "points": [{"cost": 0, "filter": {"or": filters}}]});
    let pool = json!([{"filterType": "id", "values": free}]);
    let theirs =
        json!({"points": {"budget": 6, "floor": 2, "costs": [{"points": 0, "pool": pool}]}});
    let result = check_roster(&draft(&ours), &ids, &[]).unwrap();
    assert!(result.legal && result.points == 2.0, "{result:?}");
    assert!(!joins(&theirs, &ids));
}
