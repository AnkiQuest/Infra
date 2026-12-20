//! The GitHub API and a workflow run's environment.

use std::env;
use std::fs;
use std::io::Write;
use std::process::Command;

use serde_json::Value;

/// Reads an API path of the repository, such as `commits/<sha>`.
pub fn get(path: &str) -> Result<Value, String> {
    let url = format!("repos/{}/{path}", variable("GITHUB_REPOSITORY")?);
    let output = Command::new("gh").args(["api", &url]).output();
    let output = output.map_err(|e| format!("gh: {e}"))?;
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        return Err(format!("{url}: {}", error.trim()));
    }
    serde_json::from_slice(&output.stdout).map_err(|e| format!("{url}: {e}"))
}

pub fn variable(name: &str) -> Result<String, String> {
    env::var(name).map_err(|_| format!("{name} is not set"))
}

/// The payload of the event that started the run.
pub fn event() -> Result<Value, String> {
    let path = variable("GITHUB_EVENT_PATH")?;
    let text = fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("{path}: {e}"))
}

/// Sets an output of the step.
pub fn output(name: &str, value: &str) -> Result<(), String> {
    let path = variable("GITHUB_OUTPUT")?;
    let file = fs::OpenOptions::new().append(true).open(&path);
    file.and_then(|mut file| writeln!(file, "{name}={value}"))
        .map_err(|e| format!("{path}: {e}"))
}
