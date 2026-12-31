//! The game data that Studio uses. PvPRank is the source: Studio follows the data commit of its
//! lists. The built-in copy serves only a Studio that has no connection and no kept download.

use super::{Draft, Filter, official, quick_add::Name};
use pvpoke_rust::{
    gamemaster::{GameMaster, RankingEntry, Rules, override_path},
    ranker,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap},
    sync::{LazyLock, OnceLock, PoisonError, RwLock},
};

// Static so the linker keeps one copy of each file.
static GAME_MASTER: &str = include_str!("../../../data/gamemaster.json");
static SOURCE: &str = include_str!("../../../data/SOURCE.json");
static LEAGUES: &str = include_str!("../../../data/official/leagues.json");
pub static PVPOKE_LICENSE: &str = include_str!("../../../data/LICENSE-pvpoke.txt");

/// PvPoke cups that Studio offers with their official rankings, while PvPoke has them.
pub const OFFICIAL_CUPS: [&str; 2] = ["gymbreakers", "euic2027"];

/// The lists of the seven leagues, and the open list at 500 CP.
pub const LEAGUE_LISTS: [(&str, i32); 8] = [
    ("all", 500),
    ("little", 500),
    ("all", 1500),
    ("all", 2500),
    ("all", 10000),
    ("mega", 1500),
    ("mega", 2500),
    ("mega", 10000),
];

/// The fewest known forms in the first 100 of a league list.
const MIN_TOP: usize = 80;

/// The ranking and the overrides of a cup, by their paths in PvPoke's data directory.
pub fn paths(cup: &str, cp: i32) -> [String; 2] {
    [ranker::overall_path(cup, cp), override_path(cup, cp)]
}

/// A league of PvPRank with an official Overall list.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct League {
    pub name: String,
    pub cp: i32,
    pub megas: bool,
    pub source: String,
    pub sha256: String,
    /// The first 100 form IDs of the Overall list.
    pub top: Vec<String>,
}

impl League {
    /// The first `count` forms of the Overall list, up to 100.
    pub fn first(&self, count: usize) -> &[String] {
        &self.top[..count.min(self.top.len())]
    }
}

/// Where the game data comes from.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub repository: String,
    pub commit: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blob: Option<String>,
}

/// Whether an engine gives PvPRank's own lists from the data.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RankCheck {
    pub engine: String,
    pub same: bool,
}

/// The files of one data commit, as Studio downloads and keeps them.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Bundle {
    /// The JSON text of a [`Source`]. A project archive holds the same text.
    pub source: String,
    pub game_master: String,
    /// The lists of [`paths`]. An official cup without its files is not available.
    pub files: BTreeMap<String, String>,
    pub leagues: Vec<League>,
    #[serde(default)]
    pub ranks: Option<RankCheck>,
}

/// Valid game data, ready for use.
pub struct Data {
    /// The JSON text of the source.
    pub source: String,
    pub commit: String,
    /// When PvPoke made the game master, in UTC.
    pub timestamp: String,
    /// The SHA-256 of the game master.
    pub sha256: String,
    pub game_master: String,
    pub gm: GameMaster,
    pub leagues: Vec<League>,
    /// The official cups that this data has.
    pub official_cups: Vec<&'static str>,
    pub ranks: Option<RankCheck>,
    files: BTreeMap<String, String>,
    /// The rules of each official cup and of Little Cup.
    pub(super) cups: Vec<(&'static str, Draft)>,
    pub(super) open: HashMap<i32, Vec<RankingEntry>>,
    /// The Mega lists. They give the Megas of a custom cup their moves.
    pub(super) mega: HashMap<i32, Vec<RankingEntry>>,
    /// The names that Quick add searches, after their first use.
    pub(super) names: OnceLock<Vec<Name>>,
    /// The conditions that a search finds, after their first use.
    pub(super) conditions: OnceLock<Vec<(String, Filter)>>,
}

#[derive(Deserialize)]
struct Stamp {
    timestamp: String,
}

/// The SHA-256 of `bytes` as 64 lower-case hexadecimal digits.
pub fn sha256(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn is_commit(id: &str) -> bool {
    id.len() == 40 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

impl Data {
    /// Refuses data that cannot give each league. An official cup that PvPoke removed is left out.
    pub fn new(bundle: Bundle) -> Result<Self, String> {
        let source: Source = serde_json::from_str(&bundle.source)
            .map_err(|e| format!("Invalid data source. {e}"))?;
        if source.repository != "pvpoke/pvpoke" || !is_commit(&source.commit) {
            return Err("The game data does not come from a PvPoke commit.".into());
        }
        let stamp: Stamp = serde_json::from_str(&bundle.game_master)
            .map_err(|e| format!("Invalid game master. {e}"))?;
        let gm = GameMaster::parse(bundle.game_master.as_bytes(), Rules::PvPRank)
            .map_err(|e| format!("Invalid game master. {e}"))?;
        let mut data = Data {
            source: bundle.source,
            commit: source.commit,
            timestamp: stamp.timestamp,
            sha256: sha256(bundle.game_master.as_bytes()),
            game_master: bundle.game_master,
            gm,
            leagues: bundle.leagues,
            official_cups: vec![],
            ranks: bundle.ranks,
            files: bundle.files,
            cups: vec![],
            open: HashMap::new(),
            mega: HashMap::new(),
            names: OnceLock::new(),
            conditions: OnceLock::new(),
        };
        // PvPRank can rank one league before another one, and it keeps the last Little Cup list. Such
        // a list can name a form that this game master does not have.
        for league in &mut data.leagues {
            let known = |id: &String| data.gm.pokemon_by_id(id).is_some();
            league.top.retain(known);
        }
        for (cup, cp) in LEAGUE_LISTS {
            let list = data.list(cup, cp)?;
            ranker::sources_config(&data.gm, cup, cp, &mut data.reader())
                .map_err(|e| format!("Invalid data of {cup} at {cp} CP. {e}"))?;
            match cup {
                "all" => data.open.insert(cp, list),
                "mega" => data.mega.insert(cp, list),
                _ => None,
            };
            let megas = cup == "mega";
            let league = |l: &&League| (l.cp, l.megas) == (cp, megas);
            let complete = |l: &League| l.top.len() >= MIN_TOP;
            if (cup, cp) != ("all", 500) && !data.leagues.iter().find(league).is_some_and(complete)
            {
                return Err(format!(
                    "PvPRank's list of {cup} at {cp} CP is not complete."
                ));
            }
        }
        let rules = |cup| super::official_draft(&data.gm, cup).ok();
        let cups = OFFICIAL_CUPS.into_iter().filter_map(|cup| {
            let draft = rules(cup)?;
            ranker::sources_config(&data.gm, cup, draft.cp, &mut data.reader()).ok()?;
            Some((cup, official::ranking_rules(&draft)))
        });
        let mut cups: Vec<_> = cups.collect();
        data.official_cups = cups.iter().map(|(cup, _)| *cup).collect();
        let little = rules("little").ok_or("The game data has no Little Cup.")?;
        cups.push(("little", official::ranking_rules(&little)));
        data.cups = cups;
        Ok(data)
    }

    /// The files to keep on disk.
    pub fn bundle(&self) -> Bundle {
        Bundle {
            source: self.source.clone(),
            game_master: self.game_master.clone(),
            files: self.files.clone(),
            leagues: self.leagues.clone(),
            ranks: self.ranks.clone(),
        }
    }

    pub(super) fn reader(&self) -> impl FnMut(&str) -> Result<Option<Vec<u8>>, String> + '_ {
        |path| Ok(self.files.get(path).map(|text| text.as_bytes().to_vec()))
    }

    fn list(&self, cup: &str, cp: i32) -> Result<Vec<RankingEntry>, String> {
        ranker::overall_file(&mut self.reader(), cup, cp)
            .map_err(|e| e.to_string())?
            .filter(|list| !list.is_empty())
            .ok_or_else(|| format!("No official ranking of {cup} at {cp} CP."))
    }

    /// Whether this engine gives PvPRank's own list, byte for byte, for the CP limit and the Mega
    /// switch of each open league in `lists`. New battle rules of PvPoke can need a new engine;
    /// then Studio must say that its ranks can be different.
    pub fn gives_same_ranks(&self, lists: &[(i32, bool)]) -> Result<bool, String> {
        for &(cp, megas) in lists {
            let cup = if megas { "mega" } else { "all" };
            let config = ranker::sources_config(&self.gm, cup, cp, &mut self.reader())
                .map_err(|e| e.to_string())?;
            let (_, ranked) = ranker::pipeline(&self.gm, &config, ranker::RunOptions::default())
                .map_err(|e| e.to_string())?;
            let sha256 = sha256(&ranker::encode(&ranked.overall));
            let league = self.leagues.iter().find(|l| (l.cp, l.megas) == (cp, megas));
            if league.is_none_or(|l| l.sha256 != sha256) {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

fn built_in_files() -> BTreeMap<String, String> {
    macro_rules! files {
        ($($cup:literal $cp:literal),* $(,)?) => {
            [$(
                (
                    concat!("rankings/", $cup, "/overall/rankings-", $cp, ".json"),
                    include_str!(concat!("../../../data/official/rankings/", $cup, "-", $cp, ".json")),
                ),
                (
                    concat!("overrides/", $cup, "/", $cp, ".json"),
                    include_str!(concat!("../../../data/official/overrides/", $cup, "-", $cp, ".json")),
                ),
            )*]
        };
    }
    files!(
        "all" "500", "little" "500", "all" "1500", "all" "2500", "all" "10000",
        "mega" "1500", "mega" "2500", "mega" "10000",
        "gymbreakers" "1500", "euic2027" "1500",
    )
    .map(|(path, text)| (path.into(), text.into()))
    .into()
}

/// The timestamp of the built-in game master, without loading the leagues and rankings.
pub fn built_in_timestamp() -> &'static str {
    static STAMP: LazyLock<Stamp> = LazyLock::new(|| {
        serde_json::from_str(GAME_MASTER).expect("the built-in game master has a timestamp")
    });
    &STAMP.timestamp
}

/// The copy that this build contains.
pub fn built_in() -> &'static Data {
    static BUILT_IN: LazyLock<Data> = LazyLock::new(|| {
        Data::new(Bundle {
            source: SOURCE.into(),
            game_master: GAME_MASTER.into(),
            files: built_in_files(),
            leagues: serde_json::from_str(LEAGUES).expect("the built-in leagues are valid"),
            ranks: None,
        })
        .expect("the built-in game data is valid")
    });
    &BUILT_IN
}

static CURRENT: RwLock<Option<&'static Data>> = RwLock::new(None);

/// The game data in use.
pub fn data() -> &'static Data {
    let current = *CURRENT.read().unwrap_or_else(PoisonError::into_inner);
    current.unwrap_or_else(built_in)
}

/// Uses `data` from now on. Call it only while no analysis runs: a run that reads the data two
/// times must not get two versions. The old data stays in memory because results can refer to it;
/// PvPoke releases data a few times in a week, so that is a few megabytes.
pub fn install(data: Data) -> &'static Data {
    let data: &'static Data = Box::leak(Box::new(data));
    *CURRENT.write().unwrap_or_else(PoisonError::into_inner) = Some(data);
    data
}

pub fn snapshot() -> Result<&'static GameMaster, String> {
    Ok(&data().gm)
}

/// The seven leagues of PvPRank.
pub fn leagues() -> &'static [League] {
    &data().leagues
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::support::check;
    use pvpoke_rust::gamemaster::LEAGUES;

    #[test]
    fn the_built_in_timestamp_matches_the_loaded_game_data() {
        assert_eq!(built_in_timestamp(), built_in().timestamp);
    }

    #[test]
    fn the_engine_names_the_files_that_studio_downloads() {
        let agree = |cup: &str, cp: i32| {
            let ranking = format!("rankings/{cup}/overall/rankings-{cp}.json");
            assert_eq!(
                paths(cup, cp),
                [ranking, format!("overrides/{cup}/{cp}.json")]
            );
        };
        check(300, |random| {
            let parts = ["all", "mega", "/", "..", "é", " ", "2027", "-", "{cp}"];
            let cup: String = (0..random.below(5))
                .map(|_| parts[random.below(parts.len())])
                .collect();
            agree(&cup, random.below(20_001) as i32 - 10_000);
        });
        for cup in &built_in().gm.cups {
            LEAGUES.into_iter().for_each(|cp| agree(&cup.name, cp));
        }
        let mut used: Vec<_> = LEAGUE_LISTS.map(|(_, cp)| cp).into();
        used.sort_unstable();
        used.dedup();
        assert_eq!(used, LEAGUES);
    }

    #[test]
    fn a_digest_has_two_digits_for_each_byte() {
        // The known digest of these three letters has a byte below 16.
        let digest = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(sha256(b"abc"), digest);
        assert!(is_commit(&digest[..40]));
        assert!(!is_commit(digest) && !is_commit(&digest[..40].to_uppercase()));
    }
}
