use serde::{Deserialize, Serialize};
use std::time::Duration;
use studio_formats::{Draft, import_pvprank};

const SITE: &str = "https://pvprank.win";
const FORMAT: &str = "https://pvprank.win/f/";
const CHANGED: &str = "Cannot read the published PvPRank rules. Import the format JSON instead.";

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Published {
    pub slug: String,
    pub name: String,
    pub league: i32,
    pub level_cap: i32,
}

pub(super) fn slug(input: &str) -> Result<&str, String> {
    let input = input.trim();
    let value = input.strip_prefix(FORMAT).unwrap_or(input);
    let value = value.strip_suffix('/').unwrap_or(value);
    if !(3..=48).contains(&value.len())
        || value.starts_with('-')
        || value.ends_with('-')
        || value.contains("--")
        || !value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err(format!(
            "Enter a public {FORMAT}… link without a query or a format slug."
        ));
    }
    Ok(value)
}

fn get(url: &str) -> Result<String, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(12)))
        .max_redirects(0)
        .build()
        .into();
    let mut response = agent
        .get(url)
        .call()
        .map_err(|e| format!("Cannot load PvPRank. Check the link and your connection. {e}"))?;
    if !response.status().is_success() {
        return Err("Use the direct link to a public format on pvprank.win.".into());
    }
    response
        .body_mut()
        .with_config()
        .limit(4 * 1024 * 1024)
        .read_to_string()
        .map_err(|e| format!("Cannot read the PvPRank response. {e}"))
}

// Public pages embed route data before the rankings. Read one data literal only.
// Never evaluate scripts, run expressions or resolve references to other objects.
fn literal(mut s: &str) -> Result<String, String> {
    let mut json = String::new();
    let mut depth = 0u32;
    while let Some(&byte) = s.as_bytes().first() {
        if depth == 1 && s.starts_with(",summary:") && json.starts_with('{') {
            json.push('}');
            return Ok(json);
        }
        match byte {
            b'"' => {
                let mut rest = s[1..].chars();
                json.push('"');
                loop {
                    match rest.next().ok_or(CHANGED)? {
                        '"' => break json.push('"'),
                        // PvPRank writes `<` as `\x3C`, which JSON does not have.
                        '\\' => match rest.next().ok_or(CHANGED)? {
                            'x' => json.push_str("\\u00"),
                            escaped => json.extend(['\\', escaped]),
                        },
                        c => json.push(c),
                    }
                }
                s = rest.as_str();
                continue;
            }
            b'$' => {
                let rest = s.strip_prefix("$R[").ok_or(CHANGED)?;
                let n = rest.bytes().take_while(u8::is_ascii_digit).count();
                if n == 0 {
                    return Err(CHANGED.into());
                }
                s = rest[n..].strip_prefix("]=").ok_or(CHANGED)?;
                continue;
            }
            b'!' => {
                json.push_str(match s.as_bytes().get(1) {
                    Some(b'0') => "true",
                    Some(b'1') => "false",
                    _ => return Err(CHANGED.into()),
                });
                s = &s[2..];
                continue;
            }
            b'a'..=b'z' | b'A'..=b'Z' => {
                let n = s.bytes().take_while(u8::is_ascii_alphanumeric).count();
                let (key, rest) = s.split_at(n);
                if rest.starts_with(':') {
                    json.push('"');
                    json.push_str(key);
                    json.push('"');
                } else if matches!(key, "null" | "true" | "false") {
                    json.push_str(key);
                } else {
                    return Err(CHANGED.into());
                }
                s = rest;
                continue;
            }
            b'[' | b'{' if depth < 64 => depth += 1,
            b']' | b'}' if depth > 0 => depth -= 1,
            b':' | b',' | b'0'..=b'9' | b'.' | b'-' | b' ' | b'\n' | b'\t' => (),
            _ => return Err(CHANGED.into()),
        }
        json.push(char::from(byte));
        if depth == 0 {
            return Ok(json);
        }
        s = &s[1..];
    }
    Err(CHANGED.into())
}

fn catalog(html: &str) -> Result<Vec<Published>, String> {
    let (_, data) = html.split_once("={formats:").ok_or(CHANGED)?;
    let entries: Vec<Published> = serde_json::from_str(&literal(data)?).map_err(|_| CHANGED)?;
    for entry in &entries {
        slug(&entry.slug)?;
    }
    Ok(entries)
}

fn format_page(html: &str, id: &str) -> Result<Draft, String> {
    let start = html.find(&format!("={{slug:\"{id}\",")).ok_or(CHANGED)?;
    import_pvprank(&literal(&html[start + 1..])?)
}

pub fn published() -> Result<Vec<Published>, String> {
    catalog(&get(&format!("{SITE}/published"))?)
}

pub fn import_published(input: &str) -> Result<Draft, String> {
    let id = slug(input)?;
    format_page(&get(&format!("{FORMAT}{id}"))?, id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_direct_links_and_slugs_are_allowed() {
        for allowed in ["abc-123", " https://pvprank.win/f/abc-123/ "] {
            assert_eq!(slug(allowed).unwrap(), "abc-123");
        }
        for invalid in [
            "",
            "../admin",
            "file:///abc",
            "https://pvprank.win.evil/f/abc",
            "http://pvprank.win/f/abc",
            "abc?set=old",
            "abc%2fxyz",
            "abc--xyz",
        ] {
            assert!(slug(invalid).is_err());
        }
    }

    #[test]
    fn a_name_with_a_less_than_sign_does_not_hide_the_list() {
        let html = r#"r={formats:$R[9]=[$R[10]={name:"CP \x3C 500 \\x3C \"❄\"",slug:"low-cup",league:500,levelCap:40},$R[11]={name:"Snow",slug:"ice-cup",league:500,levelCap:40}]}"#;
        let names: Vec<_> = catalog(html).unwrap().into_iter().map(|p| p.name).collect();
        assert_eq!(names, [r#"CP < 500 \x3C "❄""#, "Snow"]);
    }

    #[test]
    fn only_route_data_is_read() {
        let html = r#"<script>r={formats:$R[9]=[$R[10]={name:"Snow",slug:"ice-cup",league:500,levelCap:40}],other:fn()}</script>"#;
        assert_eq!(catalog(html).unwrap()[0].slug, "ice-cup");
        let html = r#"<script>r={slug:"ice-cup",name:"Snow \"!1\" $R[8]= ❄",description:",summary:",rules:$R[4]={league:500,levelCap:40,allowedTypes:$R[5]=["ice"],bannedTypes:$R[6]=[],allowedSpecies:$R[7]=[],bannedSpecies:$R[8]=[],shadowAllowed:!0,megaAllowed:!1},summary:$R[9]=[],set:$R[4]}</script>"#;
        let draft = format_page(html, "ice-cup").unwrap();
        assert_eq!(draft.name, "Snow \"!1\" $R[8]= ❄");
        assert!(draft.shadows && !draft.megas);
        assert!(format_page(html, "other-cup").is_err());
        for bad in [
            "$R[5]",
            "{x:fn()}",
            "[self.x]",
            "{x:!2}",
            "{x:\"abc}",
            "[1,2",
        ] {
            assert!(literal(bad).is_err());
        }
    }
}
