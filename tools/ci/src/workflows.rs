//! The rules AGENTS.md states for every repository's workflows: required
//! checks run in the merge queue and no filter leaves them pending, and only
//! pull request runs cancel each other.

use std::fs;
use std::path::Path;

use regex::Regex;
use serde_json::Value;

use crate::config::{self, Config};
use crate::{files, github};

const FOLDER: &str = ".github/workflows";

/// A pull request's newer run cancels its older one; every other run has a
/// group of its own.
const GROUP: &str = concat!(
    "${{ github.workflow }}-",
    "${{ github.event_name == 'pull_request' && github.ref || github.run_id }}"
);
const CANCEL: &str = "${{ github.event_name == 'pull_request' }}";

/// Latest wins, for workflows that never run on a branch push.
const LATEST: &str = "${{ github.workflow }}-${{ github.ref }}";

struct Workflow {
    file: String,
    yaml: Value,
}

pub fn run(config: &Config) -> Result<(), String> {
    let found = read(FOLDER.as_ref())?;
    let rules = github::get("rules/branches/master?per_page=100")?;
    let problems = problems(&found, &required(&rules), &config.other_concurrency);
    match problems.is_empty() {
        true => Ok(()),
        false => Err(problems.join("\n")),
    }
}

/// Every workflow in `folder`; one that is not YAML fails.
fn read(folder: &Path) -> Result<Vec<Workflow>, String> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).map_err(|e| format!("{}: {e}", folder.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let file = entry.file_name().to_string_lossy().into_owned();
        if file.ends_with(".yml") || file.ends_with(".yaml") {
            let text = files::text(&entry.path())?;
            let yaml = config::yaml(&text).map_err(|e| format!("{file}: {e}"))?;
            found.push(Workflow { file, yaml });
        }
    }
    Ok(found)
}

/// The names of the checks the branch's rulesets require.
fn required(rules: &Value) -> Vec<String> {
    let rules = rules.as_array().into_iter().flatten();
    rules
        .filter_map(|rule| rule["parameters"]["required_status_checks"].as_array())
        .flatten()
        .filter_map(|check| Some(check["context"].as_str()?.to_owned()))
        .collect()
}

fn problems(all: &[Workflow], required: &[String], other_concurrency: &[String]) -> Vec<String> {
    let mut found = Vec::new();
    for check in required {
        let mut producers = all.iter().filter(|workflow| workflow.produces(check));
        if !producers.any(|workflow| workflow.trigger("merge_group").is_some()) {
            found.push(format!(
                "{check}: required, but no workflow runs it on merge_group"
            ));
        }
    }
    for workflow in all {
        let file = &workflow.file;
        for trigger in workflow.filtered() {
            found.push(format!(
                "{file}: a filter on {trigger} leaves its checks pending"
            ));
        }
        if !other_concurrency.contains(file) && !workflow.cancels_well() {
            found.push(format!(
                "{file}: only pull request runs may cancel each other"
            ));
        }
    }
    found
}

impl Workflow {
    /// The settings of a trigger; null when it has none, `None` without it.
    fn trigger(&self, name: &str) -> Option<&Value> {
        match &self.yaml["on"] {
            Value::Object(on) => on.get(name),
            Value::Array(on) => on.iter().find(|on| *on == name),
            on => (on == name).then_some(on),
        }
    }

    /// The filtered triggers of a workflow that runs in the merge queue. A
    /// pull request may name its base branches: the queue is master's.
    fn filtered(&self) -> Vec<&str> {
        let has = |name: &str, filters: &[&str]| {
            let trigger = self.trigger(name);
            trigger.is_some_and(|on| filters.iter().any(|filter| on.get(filter).is_some()))
        };
        let mut found = Vec::new();
        if self.trigger("merge_group").is_none() {
            return found;
        }
        if has("pull_request", &["paths", "paths-ignore"]) {
            found.push("pull_request");
        }
        let branches = ["branches", "branches-ignore"];
        if has("merge_group", &branches) || has("merge_group", &["paths", "paths-ignore"]) {
            found.push("merge_group");
        }
        found
    }

    /// Whether one of the jobs reports as `check`. Expressions in a name
    /// stand for anything; a job of a called workflow adds its own name.
    fn produces(&self, check: &str) -> bool {
        let expression = Regex::new(r"\$\{\{.*?\}\}").expect("a valid expression");
        let jobs = self.yaml["jobs"].as_object();
        jobs.into_iter().flatten().any(|(key, job)| {
            let name = job["name"].as_str().unwrap_or(key);
            let parts: Vec<_> = expression.split(name).map(regex::escape).collect();
            let called = if job["uses"].is_string() { " / .*" } else { "" };
            let name = Regex::new(&format!("^{}{called}$", parts.join(".*")));
            name.is_ok_and(|name| name.is_match(check))
        })
    }

    fn cancels_well(&self) -> bool {
        let settings = &self.yaml["concurrency"];
        let group = &settings["group"];
        match &settings["cancel-in-progress"] {
            // Nothing is cancelled: the workflow only queues.
            Value::Null | Value::Bool(false) => true,
            Value::Bool(true) => {
                let no_branches =
                    |push: &Value| push.get("tags").is_some() && push.get("branches").is_none();
                group == LATEST && self.trigger("push").is_none_or(no_branches)
            }
            cancel => cancel == CANCEL && group == GROUP,
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// The problems of a workflow when the rulesets require `required`.
    fn check(text: &str, required: &[&str]) -> Vec<String> {
        let file = "ci.yml".to_owned();
        let yaml = config::yaml(text).unwrap();
        let required: Vec<String> = required.iter().map(|name| (*name).to_owned()).collect();
        problems(&[Workflow { file, yaml }], &required, &[])
    }

    #[test]
    fn a_required_check_runs_in_the_merge_queue() {
        let jobs = "
jobs:
  a: {name: 'Unit (${{ matrix.os }} run 1)'}
  nix: {uses: x}
  web: {}";
        let required = ["Unit (ubuntu run 1)", "nix / check", "web"];
        for on in [
            "merge_group",
            "[push, merge_group]",
            "{merge_group: {types: [a]}}",
        ] {
            assert!(
                check(&format!("on: {on}{jobs}"), &required).is_empty(),
                "{on}"
            );
        }
        for on in ["push", "[push, pull_request]", "{pull_request: }"] {
            assert_eq!(
                check(&format!("on: {on}{jobs}"), &required).len(),
                3,
                "{on}"
            );
        }
        // A longer name, or a called job's bare name, is another check.
        let other = ["website", "nix", "Unit"];
        assert_eq!(check(&format!("on: merge_group{jobs}"), &other).len(), 3);
    }

    #[test]
    fn a_filter_would_leave_a_queued_check_pending() {
        for on in [
            "{pull_request: {paths: [a]}, merge_group: }",
            "{pull_request: {paths-ignore: [a]}, merge_group: }",
            "{merge_group: {branches: [a]}}",
            "{merge_group: {paths: [a]}}",
        ] {
            assert_eq!(check(&format!("on: {on}"), &[]).len(), 1, "{on}");
        }
        assert!(check("on: {pull_request: {paths: [a]}}", &[]).is_empty());
    }

    #[test]
    fn only_pull_request_runs_cancel_each_other() {
        for (on, group, cancel, problems) in [
            ("push", GROUP, CANCEL, 0),
            ("push", LATEST, CANCEL, 1),
            ("push", GROUP, "true", 1),
            ("push", LATEST, "false", 0),
            ("release", LATEST, "true", 0),
            ("release", "other", "true", 1),
            ("{push: {tags: [a]}}", LATEST, "true", 0),
            ("{push: {branches: [master]}}", LATEST, "true", 1),
        ] {
            let settings = format!("\n  group: {group}\n  cancel-in-progress: {cancel}");
            let found = check(&format!("on: {on}\nconcurrency:{settings}"), &[]);
            assert_eq!(found.len(), problems, "{on}{settings}");
        }
    }

    #[test]
    fn a_workflow_that_is_not_yaml_fails() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("ci.yml");
        fs::write(&file, "on: push\njobs: {a: {}}\n").unwrap();
        assert_eq!(read(folder.path()).unwrap().len(), 1);
        fs::write(
            &file,
            "steps:\n  - run: grep x | cut -d: -f2- && echo a: b\n",
        )
        .unwrap();
        assert!(read(folder.path()).err().unwrap().contains("ci.yml"));
    }

    #[test]
    fn required_checks_come_from_every_ruleset() {
        let checks = |name| json!({ "required_status_checks": [{ "context": name }] });
        let rule = |name| json!({ "parameters": checks(name) });
        let rules = json!([{ "type": "deletion" }, rule("a"), rule("b")]);
        assert_eq!(required(&rules), ["a", "b"]);
    }
}
