use studio_formats::quick_add::{
    Applied, Group, GroupState, NameResult, SpeciesList, add_group, family_forms, groups,
    match_names, species_forms,
};
use studio_formats::{Draft, eligible, import_pvprank, prepare_pvprank};

const BANS: SpeciesList = SpeciesList::Bans;
const EXCEPTIONS: SpeciesList = SpeciesList::Exceptions;

/// A Master League cup that admits every form.
fn open_cup() -> Draft {
    Draft {
        cp: 10000,
        types: vec![],
        bans: vec![],
        megas: true,
        ..Draft::default()
    }
}

fn state(draft: &Draft, list: SpeciesList, group: Group) -> (usize, GroupState) {
    let all = groups(draft, list).unwrap();
    let status = all.iter().find(|s| s.group == group).unwrap();
    (status.count, status.state)
}

fn result(text: &str) -> NameResult {
    let mut found = match_names(text);
    assert_eq!(found.len(), 1, "{text}");
    found.remove(0).result
}

fn form(id: &str) -> NameResult {
    NameResult::Form(id.into())
}

#[test]
fn legendary_bans_remove_shadow_and_mega_forms_but_not_ultra_beasts() {
    let before = eligible(&open_cup()).unwrap();
    let draft = add_group(&open_cup(), BANS, Group::Legendary).unwrap();
    assert_eq!(draft.bans.len(), 77);
    assert!(!draft.bans.contains(&"lugia_shadow".into()));
    let after = eligible(&draft).unwrap();
    assert_eq!(before.len() - after.len(), 104);
    for id in [
        "lugia",
        "lugia_shadow",
        "rayquaza_mega",
        "groudon_primal",
        "zacian_crowned_sword",
    ] {
        assert!(
            before.contains(&id.into()) && !after.contains(&id.into()),
            "{id}"
        );
    }
    for id in ["necrozma_dusk_mane", "mew", "garchomp"] {
        assert!(after.contains(&id.into()), "{id}");
    }
}

#[test]
fn each_category_has_the_expected_size() {
    for (name, count) in [
        ("legendary", 77),
        ("legendary-mega", 7),
        ("mythical", 29),
        ("ultra-beast", 14),
        ("starter", 84),
        ("hisuian", 16),
    ] {
        let group = name.parse().unwrap();
        assert_eq!(state(&open_cup(), BANS, group), (count, GroupState::Off));
    }
    let error = "pseudo".parse::<Group>().unwrap_err();
    assert!(error.contains("ultra-beast"), "{error}");
}

#[test]
fn a_group_shows_what_the_list_already_covers() {
    let mut draft = open_cup();
    draft.bans = vec!["lugia".into()];
    assert_eq!(state(&draft, BANS, Group::Legendary).1, GroupState::Partial);
    let draft = add_group(&draft, BANS, Group::Legendary).unwrap();
    assert_eq!(state(&draft, BANS, Group::Legendary).1, GroupState::On);
    assert_eq!(state(&draft, BANS, Group::LegendaryMega).1, GroupState::On);
    // The bans name the base forms, which cover the Shadow forms.
    let shadows = state(&draft, BANS, Group::LegendaryShadow).1;
    assert_eq!(shadows, GroupState::Covered);
    assert_eq!(add_group(&draft, BANS, Group::Legendary).unwrap(), draft);
}

#[test]
fn removing_a_group_keeps_manual_bans_and_other_groups() {
    let mut start = open_cup();
    start.bans = vec!["garchomp".into(), "pikachu".into()];
    let mut applied = Applied::default();
    let mut add = |draft: &Draft, group| applied.add(draft, BANS, group).unwrap();
    let alolan = add(&start, Group::Alolan);
    let both = add(&alolan, Group::Legendary);
    let all = add(&both, Group::Generation(1));
    // Pikachu was there first. Mewtwo and the Alolan forms belong to the other groups.
    let next = applied.remove(&all, BANS, Group::Generation(1)).unwrap();
    assert_eq!(next, both);
    let next = applied.remove(&next, BANS, Group::Legendary).unwrap();
    assert_eq!(next, alolan);
    let next = applied.remove(&next, BANS, Group::Alolan).unwrap();
    assert_eq!(next, start);
}

#[test]
fn an_active_group_always_responds() {
    // The larger group does not keep the smaller one.
    let mut applied = Applied::default();
    let draft = applied.add(&open_cup(), BANS, Group::Legendary).unwrap();
    let next = applied.remove(&draft, BANS, Group::LegendaryMega).unwrap();
    assert_eq!(next.bans.len(), 70);
    assert_eq!(state(&next, BANS, Group::LegendaryMega).1, GroupState::Off);
    assert_eq!(state(&next, BANS, Group::Legendary).1, GroupState::Partial);
    // The Lugia ban covers one Shadow form. The group can still go.
    let mut lugia = open_cup();
    lugia.bans = vec!["lugia".into()];
    let mut applied = Applied::default();
    let draft = applied.add(&lugia, BANS, Group::LegendaryShadow).unwrap();
    let shadows = state(&draft, BANS, Group::LegendaryShadow);
    assert_eq!((draft.bans.len(), shadows), (27, (27, GroupState::On)));
    let next = applied
        .remove(&draft, BANS, Group::LegendaryShadow)
        .unwrap();
    assert_eq!(next, lugia);
    // A saved revision has no record of the groups.
    let saved = add_group(&open_cup(), BANS, Group::Paldean).unwrap();
    let next = Applied::default().remove(&saved, BANS, Group::Paldean);
    assert_eq!(next.unwrap(), open_cup());
}

#[test]
fn a_group_that_nobody_added_keeps_the_manual_entries() {
    let mut start = open_cup();
    start.bans = vec!["mewtwo_mega_x".into()];
    let mut applied = Applied::default();
    let draft = applied.add(&start, BANS, Group::Legendary).unwrap();
    let next = applied.remove(&draft, BANS, Group::LegendaryMega).unwrap();
    assert!(next.bans.contains(&"mewtwo_mega_x".into()));
    assert_eq!(next.bans.len(), 71);
}

#[test]
fn removing_a_group_keeps_the_forms_that_it_covered_for_another_group() {
    let mut applied = Applied::default();
    let mut add = |draft: &Draft, group| applied.add(draft, BANS, group).unwrap();
    // The ban on Mewtwo covers Shadow Mewtwo, so the second group does not name it.
    let first = add(&open_cup(), Group::Generation(1));
    let both = add(&first, Group::LegendaryShadow);
    assert!(!both.bans.contains(&"mewtwo_shadow".into()));
    let next = applied.remove(&both, BANS, Group::Generation(1)).unwrap();
    let shadows = state(&next, BANS, Group::LegendaryShadow);
    assert_eq!((next.bans.len(), shadows), (27, (27, GroupState::On)));
    let next = applied.remove(&next, BANS, Group::LegendaryShadow).unwrap();
    assert_eq!(next, open_cup());
}

#[test]
fn exceptions_name_exact_forms_and_keep_to_the_switches() {
    let mut draft = add_group(&open_cup(), BANS, Group::Legendary).unwrap();
    draft.megas = false;
    let allowed = species_forms(&draft, EXCEPTIONS, "mewtwo").unwrap();
    assert_eq!(allowed, ["mewtwo", "mewtwo_armored", "mewtwo_shadow"]);
    let (count, state) = state(&draft, EXCEPTIONS, Group::LegendaryMega);
    assert_eq!((count, state), (0, GroupState::Empty));
    let admitted = eligible(&EXCEPTIONS.add(&draft, &allowed)).unwrap();
    assert!(admitted.contains(&"mewtwo_shadow".into()));
    assert!(!admitted.contains(&"mewtwo_mega_x".into()));
}

#[test]
fn all_forms_and_the_evolution_family_have_different_scopes() {
    let draft = open_cup();
    assert_eq!(
        species_forms(&draft, BANS, "ninetales_alolan").unwrap(),
        ["ninetales", "ninetales_alolan"]
    );
    let family = family_forms(&draft, BANS, "ninetales").unwrap();
    assert_eq!(
        family,
        ["ninetales", "ninetales_alolan", "vulpix", "vulpix_alolan"]
    );
    let megas = species_forms(&draft, BANS, "charizard").unwrap();
    assert_eq!(megas, ["charizard", "charizard_mega_x", "charizard_mega_y"]);
}

#[test]
fn names_match_in_any_common_form() {
    for (text, id) in [
        ("LUGIA", "lugia"),
        ("Shadow Lugia", "lugia_shadow"),
        ("lugia (shadow)", "lugia_shadow"),
        ("lugia_shadow", "lugia_shadow"),
        ("Alolan Ninetales", "ninetales_alolan"),
        ("Alola Ninetales", "ninetales_alolan"),
        ("Mega Charizard X", "charizard_mega_x"),
        ("Primal Groudon", "groudon_primal"),
        ("Ho-Oh", "ho_oh"),
        ("hooh", "ho_oh"),
        ("mr mime", "mr_mime"),
        ("Farfetch’d", "farfetchd"),
        ("Nidoran♀", "nidoran_female"),
        ("Porygon Z", "porygon_z"),
        ("Giratina Origin Forme", "giratina_origin"),
        ("Shadow Giratina", "giratina_altered_shadow"),
        ("Therian Landorus", "landorus_therian"),
        ("Swalot", "swalot"),
        ("Mewtwo", "mewtwo"),
        ("Nidoran F", "nidoran_female"),
        ("Mime Jr.", "mime_jr"),
    ] {
        assert_eq!(result(text), form(id), "{text}");
    }
}

#[test]
fn an_unclear_name_never_selects_a_form() {
    let list = |ids: &[&str]| ids.iter().map(|id| (*id).to_owned()).collect::<Vec<_>>();
    assert_eq!(
        result("Giratina"),
        NameResult::Forms(list(&["giratina_altered", "giratina_origin"]))
    );
    assert_eq!(
        result("Mega Mewtwo"),
        NameResult::Forms(list(&["mewtwo_mega_x", "mewtwo_mega_y"]))
    );
    for (text, first) in [
        ("Garchmop", "garchomp"),
        ("Shadow Mewto", "mewtwo_shadow"),
        ("Jangmo", "jangmo_o"),
    ] {
        match result(text) {
            NameResult::Similar(ids) => assert_eq!(ids[0], first, "{text}: {ids:?}"),
            other => panic!("{text}: {other:?}"),
        }
    }
    match result("Giratna") {
        NameResult::Similar(ids) => assert!(ids.contains(&"giratina_origin".into())),
        other => panic!("{other:?}"),
    }
    assert_eq!(
        result("Paldean Tauros"),
        NameResult::Forms(list(&["tauros_aqua", "tauros_blaze", "tauros_combat"]))
    );
    match result("Mime") {
        NameResult::Similar(ids) => {
            assert!(ids.contains(&"mime_jr".into()) && ids.contains(&"mr_mime".into()));
        }
        other => panic!("{other:?}"),
    }
    assert!(matches!(result("Tapu"), NameResult::Similar(ids) if ids.len() == 4));
    for text in ["Wargreymon", "???", "Shadow"] {
        assert!(!matches!(result(text), NameResult::Form(_)), "{text}");
    }
    assert_eq!(result("Wargreymon"), NameResult::Unknown);
}

#[test]
fn a_list_can_use_any_separator_and_list_markers() {
    let found = match_names("1. Lugia\r\n2) Ho-Oh\n- Mew;\tlugia, , Zygarde 10%");
    let texts: Vec<_> = found.iter().map(|m| m.text.as_str()).collect();
    assert_eq!(texts, ["Lugia", "Ho-Oh", "Mew", "Zygarde 10%"]);
    assert_eq!(found[3].result, form("zygarde_10"));
}

#[test]
fn every_display_name_and_id_finds_its_own_form() {
    for p in &studio_formats::snapshot().unwrap().pokemon {
        assert_eq!(result(&p.species_id), form(&p.species_id));
        if p.species_id != "swalotm" {
            assert_eq!(
                result(&p.species_name),
                form(&p.species_id),
                "{}",
                p.species_name
            );
        }
    }
}

#[test]
fn a_cup_with_quick_bans_can_go_to_pvprank() {
    let mut draft = import_pvprank(include_str!("../../../examples/pvprank.json")).unwrap();
    for group in [Group::Legendary, Group::Mythical, Group::UltraBeast] {
        draft = add_group(&draft, BANS, group).unwrap();
    }
    let format = prepare_pvprank(&draft).unwrap().format;
    let banned = format["rules"]["bannedSpecies"].as_array().unwrap();
    assert!(banned.contains(&"lugia".into()) && banned.len() > 120);
}

#[test]
fn a_ban_covers_its_shadow_form_in_any_order() {
    let ids = ["lugia_shadow", "lugia", "mewtwo_shadow", "lugia"].map(String::from);
    assert_eq!(BANS.missing(&open_cup(), &ids), ["lugia", "mewtwo_shadow"]);
    let exact = EXCEPTIONS.missing(&open_cup(), &ids);
    assert_eq!(exact, ["lugia_shadow", "lugia", "mewtwo_shadow"]);
}
