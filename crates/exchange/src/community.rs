use serde::{Deserialize, Serialize};
use serde_json::Value;
use studio_analysis::DATA_SHA256;
use studio_formats::{Draft, import_pvpoke, snapshot};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Community {
    pub id: String,
    pub author: String,
    pub source: String,
    pub snapshot: String,
    pub draft: Draft,
}

#[derive(Deserialize)]
struct Directory {
    cups: Vec<Value>,
}

#[derive(Deserialize)]
struct Source {
    repository: String,
    commit: String,
}

pub fn community() -> Result<Vec<Community>, String> {
    let gm = snapshot()?;
    let directory: Directory = serde_json::from_str(include_str!("../../../data/gamemaster.json"))
        .map_err(|e| e.to_string())?;
    let source: Source = serde_json::from_str(include_str!("../../../data/SOURCE.json"))
        .map_err(|e| e.to_string())?;
    ["mountain", "gymbreakers", "euic2027"]
        .into_iter()
        .map(|id| {
            let format = gm
                .formats
                .iter()
                .find(|f| f.cup == id)
                .ok_or_else(|| format!("Missing format {id}."))?;
            let mut settings = directory
                .cups
                .iter()
                .find(|cup| cup["name"] == id)
                .and_then(Value::as_object)
                .ok_or_else(|| format!("Missing cup {id}."))?
                .clone();
            let source_cup = gm
                .cup_by_name(id)
                .ok_or_else(|| format!("Missing cup {id}."))?;
            settings.remove("link");
            settings.remove("includeLowStatProduct");
            settings.insert("name".into(), "custom".into());
            settings.insert("league".into(), format.cp.into());
            let mut draft = import_pvpoke(&Value::Object(settings).to_string())?;
            if !source_cup.include_low_stat_product {
                draft.advanced.get_or_insert_default().stat_product_floor = true;
            }
            Ok(Community {
                id: id.into(),
                author: "Uncredited".into(),
                source: format!(
                    "https://github.com/{}/tree/{}",
                    source.repository, source.commit
                ),
                snapshot: DATA_SHA256.into(),
                draft,
            })
        })
        .collect()
}
