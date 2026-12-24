use serde::Serialize;
use studio_formats::{Draft, data, official_draft};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Community {
    pub id: String,
    pub author: String,
    pub source: String,
    pub snapshot: String,
    pub draft: Draft,
}

pub fn community() -> Result<Vec<Community>, String> {
    let data = data();
    data.official_cups
        .iter()
        .map(|&id| {
            let draft = official_draft(&data.gm, id)?;
            Ok(Community {
                id: id.into(),
                author: "Uncredited".into(),
                source: format!("https://github.com/pvpoke/pvpoke/tree/{}", data.commit),
                snapshot: data.sha256.clone(),
                draft,
            })
        })
        .collect()
}
