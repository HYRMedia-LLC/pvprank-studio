use serde::{Deserialize, Serialize};
use studio_analysis::DATA_SHA256;
use studio_formats::{Draft, OFFICIAL_CUPS, PVPOKE_SOURCE, official_draft, snapshot};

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

pub fn community() -> Result<Vec<Community>, String> {
    let gm = snapshot()?;
    let source: Source = serde_json::from_str(PVPOKE_SOURCE).map_err(|e| e.to_string())?;
    OFFICIAL_CUPS
        .into_iter()
        .map(|id| {
            let draft = official_draft(gm, id)?;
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
