//! New game data in a process that already used the built-in data. `install` changes the whole
//! process, so this file has one test.

use serde_json::{Value, json};
use studio_formats::{
    Data, built_in, conditions, data, install, leagues,
    quick_add::{NameResult, match_names},
    snapshot,
};

#[test]
fn each_search_uses_the_new_data_after_an_install() {
    let name = || match_names("Froslass Mega").remove(0).result;
    let form = NameResult::Form("froslass_mega".into());
    assert_ne!(name(), form);
    assert!(conditions::find("frozen wail").is_empty());

    let mut bundle = built_in().bundle();
    let mut gm: Value = serde_json::from_str(&bundle.game_master).unwrap();
    gm["timestamp"] = json!("2026-12-24 17:14:30");
    let moves = gm["moves"].as_array_mut().unwrap();
    let mut wail = moves
        .iter()
        .find(|m| m["moveId"] == "ICE_BEAM")
        .unwrap()
        .clone();
    wail["moveId"] = json!("FROZEN_WAIL");
    wail["name"] = json!("Frozen Wail");
    moves.push(wail);
    let pokemon = gm["pokemon"].as_array_mut().unwrap();
    let base = pokemon.iter().find(|p| p["speciesId"] == "froslass");
    let mut mega = base.unwrap().clone();
    mega["speciesId"] = json!("froslass_mega");
    mega["speciesName"] = json!("Froslass (Mega)");
    mega["tags"] = json!(["mega"]);
    mega["chargedMoves"]
        .as_array_mut()
        .unwrap()
        .push(json!("FROZEN_WAIL"));
    pokemon.push(mega);
    bundle.game_master = gm.to_string();
    // PvPRank can rank a league on other data, with a form that this game master does not have.
    bundle.leagues[0].top[3] = "a_later_form".into();
    let new = Data::new(bundle.clone()).unwrap();
    assert_ne!(new.sha256, built_in().sha256);
    install(new);

    assert_eq!(data().timestamp, "2026-12-24 17:14:30");
    assert!(snapshot().unwrap().pokemon_by_id("froslass_mega").is_some());
    assert_eq!(name(), form);
    assert_eq!(conditions::find("frozen wail").len(), 1);
    assert_eq!(leagues()[0].top.len(), 99);

    // Data that cannot give a league, or that comes from another place, never replaces good data.
    let mut empty = bundle.clone();
    empty.leagues[1].top.clear();
    let mut missing = bundle.clone();
    missing
        .files
        .remove("rankings/mega/overall/rankings-1500.json");
    let mut other = bundle;
    other.source = other.source.replace("pvpoke/pvpoke", "someone/pvpoke");
    for refused in [empty, missing, other] {
        assert!(Data::new(refused).is_err());
    }
}
