//! `.github/ankiquest-ci.yml`: what the commands need to know about the
//! repository they run in. An unknown key fails, so a typo can't turn a
//! check off.

use std::path::Path;

use serde::Deserialize;
use serde_json::{Map, Value};
use yaml_rust2::{Yaml, YamlLoader};

use crate::files;

const FILE: &str = ".github/ankiquest-ci.yml";

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Config {
    /// Server folders and where their JSON files go.
    pub server_data: Vec<Pair>,
    /// Pinned art assets the tests read, fetched with the server's data.
    pub test_art: Option<Art>,
    /// Workflows whose concurrency is upstream's, not ours.
    pub other_concurrency: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pair {
    pub from: String,
    pub to: String,
    /// The repository's own files in `to`, which the copy never touches.
    #[serde(default)]
    pub keep: Vec<String>,
    /// Server files left out, because another source has them.
    #[serde(default)]
    pub skip: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Art {
    pub to: String,
    pub assets: Vec<String>,
}

/// The repository's configuration; empty without the file.
pub fn read() -> Result<Config, String> {
    let path = Path::new(FILE);
    if !path.exists() {
        return Ok(Config::default());
    }
    parse(&files::text(path)?).map_err(|e| format!("{FILE}: {e}"))
}

pub fn parse(text: &str) -> Result<Config, String> {
    serde_json::from_value(yaml(text)?).map_err(|e| e.to_string())
}

/// The one YAML document in `text`.
pub fn yaml(text: &str) -> Result<Value, String> {
    let documents = YamlLoader::load_from_str(text).map_err(|e| e.to_string())?;
    match documents.as_slice() {
        [document] => value(document),
        _ => Err("expected one YAML document".to_owned()),
    }
}

fn value(yaml: &Yaml) -> Result<Value, String> {
    Ok(match yaml {
        Yaml::Null => Value::Null,
        Yaml::Boolean(flag) => (*flag).into(),
        Yaml::Integer(number) => (*number).into(),
        Yaml::Real(text) | Yaml::String(text) => text.as_str().into(),
        Yaml::Array(items) => Value::Array(items.iter().map(value).collect::<Result<_, _>>()?),
        Yaml::Hash(entries) => {
            let mut map = Map::new();
            for (key, entry) in entries {
                let key = key.as_str().ok_or("a key is not text")?;
                map.insert(key.to_owned(), value(entry)?);
            }
            Value::Object(map)
        }
        Yaml::Alias(_) | Yaml::BadValue => return Err("unsupported YAML value".to_owned()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_misspelt_key_fails() {
        let good = "server_data: [{from: a, to: b, keep: [c]}]";
        assert_eq!(parse(good).unwrap().server_data.len(), 1);
        assert!(parse(&good.replace("keep", "kept")).is_err());
        assert!(parse("server_date: []").is_err());
    }
}
