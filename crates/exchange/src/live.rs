//! Follows the game data of PvPRank. PvPRank names the PvPoke commit of its lists. Studio then
//! reads the same files of that commit from PvPoke, and the league lists from PvPRank.

use pvpoke_rust::gamemaster::trim_rankings;
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    env,
    sync::{Mutex, PoisonError},
    thread,
    time::{Duration, Instant},
};
use studio_analysis::ENGINE;
use studio_formats::{
    Bundle, Data, LEAGUE_LISTS, League, OFFICIAL_CUPS, RankCheck, Source, paths, sha256,
};

const SITE: &str = "https://pvprank.win";
const REPOSITORY: &str = "pvpoke/pvpoke";
const GAME_MASTER: &str = "gamemaster.json";
const MAX_FILE: u64 = 32 * 1024 * 1024;

/// The page, the CP limit and the Mega switch of each league, in the order of the League list.
const LEAGUES: [(&str, &str, i32, bool); 7] = [
    ("Little Cup", "little-500", 500, false),
    ("Great League", "great", 1500, false),
    ("Ultra League", "ultra", 2500, false),
    ("Master League", "master", 10000, false),
    ("Mega Great League", "mega-1500", 1500, true),
    ("Mega Ultra League", "mega-2500", 2500, true),
    ("Mega Master League", "mega-10000", 10000, true),
];

/// Studio waits this long before it downloads refused data again.
const REFUSED: Duration = Duration::from_secs(5 * 60);

/// The version of a list on PvPRank.
#[derive(Clone, PartialEq)]
struct Listed {
    commit: String,
    sha256: String,
}

/// Where the files come from. Tests give their own.
trait Web: Sync {
    /// The `x-pvprank-data-commit` and the `etag` of a list.
    fn listed(&self, url: &str) -> Result<Listed, String>;
    /// The text of a file, or `None` when it does not exist.
    fn text(&self, url: &str) -> Result<Option<String>, String>;
}

struct Internet(ureq::Agent);

impl Internet {
    fn new() -> Self {
        let config = ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(5)))
            .timeout_global(Some(Duration::from_secs(60)))
            .max_redirects(0)
            .http_status_as_error(false);
        Internet(config.build().into())
    }
}

impl Web for Internet {
    fn listed(&self, url: &str) -> Result<Listed, String> {
        let response = self.0.head(url).call().map_err(|e| e.to_string())?;
        if response.status() != 200 {
            return Err(format!("{url} gave HTTP {}.", response.status()));
        }
        let header = |name: &str| {
            let value = response.headers().get(name).and_then(|v| v.to_str().ok());
            value.ok_or_else(|| format!("{url} has no {name}."))
        };
        let tag = header("etag")?;
        Ok(Listed {
            commit: header("x-pvprank-data-commit")?.into(),
            sha256: tag.trim_start_matches("W/").trim_matches('"').into(),
        })
    }

    fn text(&self, url: &str) -> Result<Option<String>, String> {
        let mut response = self.0.get(url).call().map_err(|e| e.to_string())?;
        if response.status() == 404 {
            return Ok(None);
        }
        if response.status() != 200 {
            return Err(format!("{url} gave HTTP {}.", response.status()));
        }
        let body = response.body_mut().with_config().limit(MAX_FILE);
        body.read_to_string().map(Some).map_err(|e| e.to_string())
    }
}

/// The results of `work` on each item, all at the same time.
fn each<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    thread::scope(|scope| {
        let threads: Vec<_> = items
            .iter()
            .map(|item| scope.spawn(|| work(item)))
            .collect();
        let results = threads
            .into_iter()
            .map(|t| t.join().expect("a download does not panic"));
        results.collect()
    })
}

fn list_url(page: &str, cp: i32) -> String {
    format!("{SITE}/data/main/{page}/overall/rankings-{cp}.json")
}

fn league(web: &impl Web, name: &str, page: &str, cp: i32, megas: bool) -> Result<League, String> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Ranked {
        species_id: String,
    }
    let url = list_url(page, cp);
    let text = web
        .text(&url)?
        .ok_or_else(|| format!("{url} does not exist."))?;
    let list: Vec<Ranked> = serde_json::from_str(&text).map_err(|e| format!("{url}: {e}"))?;
    Ok(League {
        name: name.into(),
        cp,
        megas,
        source: format!("{SITE}/rankings/{page}"),
        sha256: sha256(text.as_bytes()),
        top: list
            .into_iter()
            .take(100)
            .map(|entry| entry.species_id)
            .collect(),
    })
}

/// The seven league lists that PvPRank has now.
fn leagues(web: &impl Web) -> Result<Vec<League>, String> {
    let lists = each(&LEAGUES, |(name, page, cp, megas)| {
        league(web, name, page, *cp, *megas)
    });
    lists.into_iter().collect()
}

/// The JSON text of the [`Source`] of a PvPoke commit.
fn source(commit: &str) -> Result<String, String> {
    let source = Source {
        repository: REPOSITORY.into(),
        commit: commit.into(),
        blob: None,
    };
    serde_json::to_string(&source).map_err(|e| e.to_string())
}

/// The game master and the lists of a PvPoke commit, without a byte-order mark.
fn files(web: &impl Web, commit: &str) -> Result<(String, BTreeMap<String, String>), String> {
    let cups = OFFICIAL_CUPS.map(|cup| (cup, 1500));
    let mut wanted = vec![(GAME_MASTER.to_owned(), true)];
    for (i, (cup, cp)) in LEAGUE_LISTS.into_iter().chain(cups).enumerate() {
        // PvPoke removes an official cup some time after its season.
        let needed = i < LEAGUE_LISTS.len();
        wanted.extend(paths(cup, cp).map(|path| (path, needed)));
    }
    let texts = each(&wanted, |(path, needed)| {
        let url =
            format!("https://raw.githubusercontent.com/{REPOSITORY}/{commit}/src/data/{path}");
        let text = web.text(&url)?;
        if text.is_none() && *needed {
            return Err(format!("{url} does not exist."));
        }
        let file = |text: String| {
            let text = text.trim_start_matches('\u{feff}');
            if path.starts_with("rankings/") {
                let list = trim_rankings(text.as_bytes()).map_err(|e| format!("{path}: {e}"))?;
                String::from_utf8(list).map_err(|e| format!("{path}: {e}"))
            } else {
                Ok(text.to_owned())
            }
        };
        text.map(file).transpose()
    });
    let mut files = BTreeMap::new();
    for ((path, _), text) in wanted.into_iter().zip(texts) {
        if let Some(text) = text? {
            files.insert(path, text);
        }
    }
    let game_master = files
        .remove(GAME_MASTER)
        .expect("the game master is needed");
    Ok((game_master, files))
}

/// Great League in `LEAGUES`. Little Cup can stay on older data, so its commit does not count.
const GREAT: usize = 1;

/// The lists in `LEAGUES` that Studio calculates to check its engine: Great, Ultra, Master and one
/// Mega list. The other two Mega lists would make the first start longer.
const COMPARED: [usize; 4] = [GREAT, 2, 3, 4];

fn same_lists(current: &Data, listed: &[Listed]) -> bool {
    LEAGUES
        .iter()
        .zip(listed)
        .all(|((_, _, cp, megas), listed)| {
            let league = |l: &&League| (l.cp, l.megas) == (*cp, *megas);
            let known = current.leagues.iter().find(league);
            known.is_some_and(|l| l.sha256 == listed.sha256)
        })
}

fn follow(web: &impl Web, current: &Data) -> Result<Option<Data>, String> {
    let listed: Vec<Listed> = each(&LEAGUES, |(_, page, cp, _)| {
        web.listed(&list_url(page, *cp))
    })
    .into_iter()
    .collect::<Result<_, _>>()?;
    // Little Cup is a list of its own, which PvPRank can keep on older data.
    let same_commit = listed[GREAT].commit == current.commit;
    let checked = current.ranks.as_ref().is_some_and(|r| r.engine == ENGINE);
    if same_commit && same_lists(current, &listed) && checked {
        return Ok(None);
    }
    static LAST: Mutex<Option<(Vec<Listed>, Instant, String)>> = Mutex::new(None);
    let last = || LAST.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((refused, at, error)) = &*last()
        && *refused == listed
        && at.elapsed() < REFUSED
    {
        return Err(error.clone());
    }
    let found = download(web, current, &listed);
    *last() = found
        .as_ref()
        .err()
        .map(|e| (listed, Instant::now(), e.clone()));
    found.map(Some)
}

/// The data of the lists that PvPRank has now. It uses the files of `current` that did not change.
fn download(web: &impl Web, current: &Data, listed: &[Listed]) -> Result<Data, String> {
    let commit = &listed[GREAT].commit;
    let mut bundle = current.bundle();
    if *commit != current.commit {
        bundle.source = source(commit)?;
        (bundle.game_master, bundle.files) = files(web, commit)?;
    }
    if !same_lists(current, listed) {
        bundle.leagues = leagues(web)?;
    }
    let mut data = checked_data(bundle)?;
    // PvPRank can rank one league before another one. A list of older data cannot be equal.
    let current = COMPARED
        .into_iter()
        .filter(|i| listed[*i].commit == *commit)
        .map(|i| (LEAGUES[i].2, LEAGUES[i].3));
    let compared: Vec<_> = current.collect();
    data.ranks = Some(RankCheck {
        engine: ENGINE.into(),
        same: data.gives_same_ranks(&compared)?,
    });
    Ok(data)
}

fn checked_data(bundle: Bundle) -> Result<Data, String> {
    Data::new(bundle).map_err(|e| format!("Studio cannot use the new game data. {e}"))
}

/// The files for the built-in copy of a build: the PvPoke files of the commit of `current`, or with
/// `latest` of the commit that PvPRank uses now, and the league lists of PvPRank.
pub fn built_in_files(current: &Data, latest: bool) -> Result<Bundle, String> {
    fresh(&Internet::new(), current, latest)
}

fn fresh(web: &impl Web, current: &Data, latest: bool) -> Result<Bundle, String> {
    let (_, page, cp, _) = LEAGUES[GREAT];
    let now = || web.listed(&list_url(page, cp)).map(|listed| listed.commit);
    let commit = if latest {
        now()?
    } else {
        current.commit.clone()
    };
    let (game_master, files) = files(web, &commit)?;
    let bundle = Bundle {
        source: source(&commit)?,
        game_master,
        files,
        leagues: leagues(web)?,
        ranks: None,
    };
    // The league lists must come from the same data as the other files.
    if latest && now()? != commit {
        return Err("PvPRank changed its data during the download. Try again.".into());
    }
    checked_data(bundle.clone())?;
    Ok(bundle)
}

/// The game data that PvPRank uses now, or `None` when `current` is the same. With
/// `PVPRANK_STUDIO_OFFLINE` set, Studio makes no request and the answer is `None`.
pub fn refresh(current: &Data) -> Result<Option<Data>, String> {
    if env::var_os("PVPRANK_STUDIO_OFFLINE").is_some_and(|v| !v.is_empty()) {
        return Ok(None);
    }
    follow(&Internet::new(), current)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use studio_formats::built_in;

    const NEW: &str = "2b9adddd00000000000000000000000000000000";
    const NEXT: &str = "3b9adddd00000000000000000000000000000000";

    /// PvPRank and PvPoke with the built-in files, on a commit of the test.
    struct Fake {
        commit: &'static str,
        missing: Vec<&'static str>,
        requests: Mutex<Vec<String>>,
    }

    impl Fake {
        fn new(commit: &'static str) -> Self {
            Fake {
                commit,
                missing: vec![],
                requests: Mutex::default(),
            }
        }
    }

    impl Web for Fake {
        fn listed(&self, url: &str) -> Result<Listed, String> {
            let (_, page, cp, megas) = LEAGUES
                .into_iter()
                .find(|(_, page, ..)| url.contains(&format!("/{page}/")))
                .unwrap();
            assert_eq!(url, list_url(page, cp));
            let mut leagues = built_in().leagues.iter();
            let league = leagues.find(|l| (l.cp, l.megas) == (cp, megas));
            Ok(Listed {
                commit: self.commit.into(),
                sha256: league.unwrap().sha256.clone(),
            })
        }

        fn text(&self, url: &str) -> Result<Option<String>, String> {
            self.requests.lock().unwrap().push(url.into());
            if self.missing.iter().any(|path| url.contains(path)) {
                return Ok(None);
            }
            let root = "https://raw.githubusercontent.com/pvpoke/pvpoke/";
            let path = url.strip_prefix(root).unwrap();
            let path = path
                .strip_prefix(&format!("{}/src/data/", self.commit))
                .unwrap();
            let bundle = built_in().bundle();
            Ok(Some(match path {
                "gamemaster.json" => format!("\u{feff}{}", bundle.game_master),
                path => bundle.files[path].clone(),
            }))
        }
    }

    #[test]
    fn new_data_of_pvprank_replaces_the_data_in_use() {
        let web = Fake::new(NEW);
        let data = follow(&web, built_in()).unwrap().unwrap();
        assert_eq!(data.commit, NEW);
        assert_eq!(data.sha256, built_in().sha256);
        assert_eq!(data.official_cups, built_in().official_cups);
        assert!(data.ranks.as_ref().unwrap().same);
        // 11 cups with two files each, and the game master. The league lists did not change.
        assert_eq!(web.requests.lock().unwrap().len(), 23);

        let again = Fake::new(NEW);
        assert!(follow(&again, &data).unwrap().is_none());
        assert!(again.requests.lock().unwrap().is_empty());
    }

    #[test]
    fn the_rank_check_covers_each_league_and_ignores_a_list_of_older_data() {
        /// PvPRank has the lists of `data`. The Ultra League list comes from the commit `ultra`.
        struct Lists<'a>(&'a Data, &'static str);
        impl Web for Lists<'_> {
            fn listed(&self, url: &str) -> Result<Listed, String> {
                let page = LEAGUES
                    .iter()
                    .find(|(_, page, cp, _)| url == list_url(page, *cp));
                let (name, _, cp, megas) = page.unwrap();
                let mut leagues = self.0.leagues.iter();
                let league = leagues.find(|l| (l.cp, l.megas) == (*cp, *megas)).unwrap();
                let ultra = *name == "Ultra League";
                Ok(Listed {
                    commit: if ultra { self.1 } else { NEW }.into(),
                    sha256: league.sha256.clone(),
                })
            }
            fn text(&self, url: &str) -> Result<Option<String>, String> {
                Fake::new(NEW).text(url)
            }
        }
        let changed = |name: &str| {
            let mut bundle = built_in().bundle();
            let league = bundle.leagues.iter_mut().find(|l| l.name == name);
            league.unwrap().sha256 = sha256(name.as_bytes());
            Data::new(bundle).unwrap()
        };
        let same = |name, ultra| {
            let current = changed(name);
            let data = follow(&Lists(&current, ultra), &current).unwrap().unwrap();
            data.ranks.unwrap().same
        };
        for name in ["Ultra League", "Master League", "Mega Great League"] {
            assert!(!same(name, NEW), "{name}");
        }
        assert!(same("Ultra League", NEXT));
        // Public data cannot reproduce the Little Cup list.
        assert!(same("Little Cup", NEW));
    }

    #[test]
    fn a_removed_cup_is_left_out_and_a_missing_league_keeps_the_old_data() {
        let mut web = Fake::new(NEXT);
        web.missing = vec!["/mountain/"];
        let data = follow(&web, built_in()).unwrap().unwrap();
        assert_eq!(data.official_cups, ["gymbreakers", "euic2027"]);

        web.missing = vec!["rankings/mega/overall/rankings-2500"];
        let error = follow(&web, built_in()).err().unwrap();
        assert!(error.contains("mega"), "{error}");
        // Studio does not download the same refused data again at the next check.
        web.requests.lock().unwrap().clear();
        assert_eq!(follow(&web, built_in()).err().unwrap(), error);
        assert!(web.requests.lock().unwrap().is_empty());
    }

    #[test]
    fn the_built_in_copy_has_the_files_of_the_shipped_download() {
        struct Copy(Fake, Mutex<Vec<&'static str>>);
        impl Web for Copy {
            fn listed(&self, url: &str) -> Result<Listed, String> {
                let commit = self.1.lock().unwrap().remove(0).into();
                Ok(Listed {
                    commit,
                    ..self.0.listed(url)?
                })
            }
            fn text(&self, url: &str) -> Result<Option<String>, String> {
                let Some(page) = url.strip_prefix(SITE) else {
                    return self.0.text(url);
                };
                let (_, _, cp, megas) = LEAGUES
                    .into_iter()
                    .find(|(_, name, ..)| page.contains(&format!("/{name}/")))
                    .unwrap();
                let mut leagues = built_in().leagues.iter();
                let league = leagues.find(|l| (l.cp, l.megas) == (cp, megas)).unwrap();
                let list = league
                    .top
                    .iter()
                    .map(|id| serde_json::json!({"speciesId": id}));
                Ok(Some(serde_json::Value::from_iter(list).to_string()))
            }
        }
        let copy = |commit, commits: &[&'static str], missing: &[&'static str]| {
            let web = Fake {
                missing: missing.into(),
                ..Fake::new(commit)
            };
            let latest = !commits.is_empty();
            fresh(&Copy(web, Mutex::new(commits.into())), built_in(), latest)
        };
        // The game master of the test has a byte-order mark.
        let new = copy(NEW, &[NEW, NEW], &[]).unwrap();
        assert!(new.source.contains(NEW));
        assert!(new.game_master == built_in().game_master);
        let old = built_in().bundle().files;
        assert!(new.files.keys().eq(old.keys()));
        for (path, text) in &new.files {
            let json = |text| serde_json::from_str::<serde_json::Value>(text).unwrap();
            assert!(json(text) == json(&old[path]), "{path}");
        }
        assert_eq!(new.leagues[1].top, built_in().leagues[1].top);

        let same = copy(&built_in().commit, &[], &[]).unwrap();
        assert!(same.source.contains(&built_in().commit));
        let removed = copy(NEW, &[NEW, NEW], &["/mountain/"]).unwrap();
        assert_eq!(removed.files.len(), 20);
        assert!(copy(NEW, &[NEW, NEW], &["/little/"]).is_err());
        let error = copy(NEW, &[NEW, NEXT], &[]).unwrap_err();
        assert!(error.contains("Try again"), "{error}");
    }

    fn trim(text: &str) -> Result<String, pvpoke_rust::gamemaster::Error> {
        trim_rankings(text.as_bytes()).map(|list| String::from_utf8(list).unwrap())
    }

    #[test]
    fn a_trimmed_list_keeps_what_the_ranker_reads() {
        let text = r#"[{"speciesId":"a","rating":1,"score":99.0,"scores":[1],"moveset":["X","Y"],
            "moves":{"fastMoves":[{"moveId":"X","uses":3},{"moveId":"Z","uses":1}],"chargedMoves":[]}}]"#;
        assert_eq!(
            trim(text).unwrap(),
            r#"[{"speciesId":"a","score":99.0,"moveset":["X","Y"],"moves":{"fastMoves":[{"moveId":"X"}]}}]"#
        );
        // The engine also reads a fast move in a list, as PvPoke can write it.
        let text = r#"[{"speciesId":"a","score":1,"moveset":[["X"],"Y"],"moves":{}}]"#;
        assert_eq!(trim(text).unwrap(), text);
        // A missing score is an error, never a default.
        assert!(trim(r#"[{"speciesId":"a","moveset":[],"moves":{}}]"#).is_err());
    }

    #[test]
    fn each_ranking_file_has_the_values_of_pvpoke_and_no_more() {
        use serde_json::{Value, json};
        struct Same(String);
        impl Web for Same {
            fn listed(&self, _: &str) -> Result<Listed, String> {
                Err("not used".into())
            }
            fn text(&self, _: &str) -> Result<Option<String>, String> {
                Ok(Some(self.0.clone()))
            }
        }
        crate::support::check(80, |random| {
            let mut list = vec![];
            let mut wanted = vec![];
            for i in 0..random.below(4) {
                let score = random.below(1000) as f64 / 10.0;
                let moveset = vec!["A"; random.below(4)];
                let mut entry =
                    json!({"speciesId": format!("é{i}"), "score": score, "moveset": moveset});
                let mut moves = [json!({}), json!({})];
                for (name, most) in [
                    ("fastMoves", 1),
                    ("chargedMoves", 2),
                    ("extraChargedMoves", 1),
                ] {
                    let count = random.below(4);
                    if count > 0 {
                        let used = |uses| json!({"moveId": format!("M{uses}"), "uses": uses});
                        let id = |uses| json!({"moveId": format!("M{uses}")});
                        moves[0][name] = (0..count).map(used).collect();
                        moves[1][name] = (0..count.min(most)).map(id).collect();
                    }
                }
                let [all, first] = moves;
                entry["moves"] = first;
                wanted.push(entry.clone());
                entry["moves"] = all;
                entry["rating"] = json!(random.below(1000));
                entry["matchups"] = json!([{"opponent": "a", "rating": 1}]);
                list.push(entry);
            }
            let mark = ["", "\u{feff}"][random.below(2)];
            let list = format!("{mark}{}", Value::from(list));
            let files = files(&Same(list), NEW).unwrap().1;
            let rankings = files
                .iter()
                .filter(|(path, _)| path.starts_with("rankings/"));
            for (_, text) in rankings {
                let new: Value = serde_json::from_str(text).unwrap();
                assert_eq!(new, Value::from(wanted.clone()));
                assert_eq!(&trim(text).unwrap(), text);
            }
        });
    }

    /// Prints the best time of some runs. Run it with `--release` and `--ignored --nocapture`.
    #[test]
    #[ignore = "a benchmark"]
    fn benchmark() {
        /// Each ranking has the entries of a PvPoke file, with the fields that Studio removes.
        struct Full(String);
        impl Web for Full {
            fn listed(&self, _: &str) -> Result<Listed, String> {
                Err("not used".into())
            }
            fn text(&self, url: &str) -> Result<Option<String>, String> {
                let ranking = url.contains("/rankings/");
                Ok(Some(if ranking { &self.0 } else { "[]" }.into()))
            }
        }
        let matchup = r#"{"opponent":"corsola_galarian","rating":510}"#;
        let used = r#"{"moveId":"DOUBLE_IRON_BASH","uses":47479}"#;
        let entry = |i| {
            let (matchups, moves) = ([matchup; 5].join(","), [used; 7].join(","));
            format!(
                r#"{{"speciesId":"form_{i}","speciesName":"Form","rating":427,"matchups":[{matchups}],
                "counters":[{matchups}],"moves":{{"fastMoves":[{used}],"chargedMoves":[{moves}]}},
                "moveset":["A","B","C"],"score":94.1,"scores":[88.3,87.2,91.2,95.2,85,94]}}"#
            )
        };
        let web = Full(format!(
            "[{}]",
            (0..1100).map(entry).collect::<Vec<_>>().join(",")
        ));
        let time = |_| {
            let start = std::time::Instant::now();
            assert_eq!(files(&web, NEW).unwrap().1.len(), 22);
            start.elapsed().as_secs_f64() * 1e3
        };
        let time = (0..40).map(time).fold(f64::INFINITY, f64::min);
        println!("bench trim_11_rankings {time:.6}");
    }

    /// The real services. Run it with `--ignored`; `STUDIO_DATA_COMMIT` selects a PvPoke commit.
    #[test]
    #[ignore = "needs a connection"]
    fn the_real_data_is_valid() {
        let web = Internet::new();
        let mut bundle = built_in().bundle();
        if let Ok(commit) = env::var("STUDIO_DATA_COMMIT") {
            bundle.source = format!(r#"{{"repository":"{REPOSITORY}","commit":"{commit}"}}"#);
            (bundle.game_master, bundle.files) = files(&web, &commit).unwrap();
        }
        let data = Data::new(bundle).unwrap();
        println!(
            "{} {} {:?}",
            data.commit, data.timestamp, data.official_cups
        );
        assert!(data.gives_same_ranks(&[(1500, false)]).unwrap());
        let started = std::time::Instant::now();
        let live = follow(&web, &data).unwrap();
        let live = live.expect("the ranks were not checked");
        println!(
            "{} {:?} in {:?}",
            live.commit,
            live.ranks,
            started.elapsed()
        );
        assert!(live.ranks.unwrap().same);
    }
}
