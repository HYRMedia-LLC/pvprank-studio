use pvpoke_rust::gamemaster::{Filter, FilterType};
use serde::{Deserialize, Serialize};
use studio_analysis::DATA_SHA256;
use studio_formats::{Draft, PVPOKE_SOURCE, import_pvpoke, snapshot};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Community {
    pub id: String,
    pub author: String,
    pub source: String,
    pub snapshot: String,
    pub draft: Draft,
}

#[derive(Deserialize)]
struct Source {
    repository: String,
    commit: String,
}

fn rules(filters: &[Filter]) -> Vec<serde_json::Value> {
    filters
        .iter()
        .map(|filter| {
            let kind = match filter.filter_type {
                FilterType::Type => "type",
                FilterType::Id => "id",
                FilterType::Tag => "tag",
                _ => "other",
            };
            serde_json::json!({ "filterType": kind, "values": &filter.values })
        })
        .collect()
}

pub fn community() -> Result<Vec<Community>, String> {
    let gm = snapshot()?;
    let source: Source = serde_json::from_str(PVPOKE_SOURCE).map_err(|e| e.to_string())?;
    ["mountain", "gymbreakers", "euic2027"]
        .into_iter()
        .map(|id| {
            let format = gm
                .formats
                .iter()
                .find(|f| f.cup == id)
                .ok_or_else(|| format!("Missing format {id}."))?;
            let source_cup = gm
                .cup_by_name(id)
                .ok_or_else(|| format!("Missing cup {id}."))?;
            let settings = serde_json::json!({
                "name": "custom",
                "title": format.title,
                "league": format.cp,
                "include": rules(&source_cup.include),
                "exclude": rules(&source_cup.exclude),
            });
            let mut draft = import_pvpoke(&settings.to_string())?;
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
