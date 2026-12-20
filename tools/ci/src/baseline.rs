//! Finds the screenshot baseline a change is compared with: the one
//! screenshot_store.yml stored for the exact base commit, from a push or a
//! dispatch, never a pull request's. It waits while that run still draws.
//! Outputs `base`, the commit, and `run-id`, the run with the artifact.

use std::thread;
use std::time::Duration;

use serde_json::Value;

use crate::github;

const WORKFLOW: &str = "screenshot_store.yml";
const TRUSTED_EVENTS: [&str; 2] = ["push", "workflow_dispatch"];
const RETRY: Duration = Duration::from_secs(30);
const TRIES_A_MINUTE: u32 = 2;

type Get<'a> = &'a mut dyn FnMut(&str) -> Result<Value, String>;

pub fn run(artifact: &str, minutes: u32) -> Result<(), String> {
    let get: Get = &mut github::get;
    let sha = github::variable("GITHUB_SHA")?;
    let base = base(&github::event()?, &sha, get)?;
    github::output("base", &base)?;
    let id = wait(&base, artifact, minutes, get, &mut thread::sleep)?;
    github::output("run-id", &id.to_string())
}

/// The commit the change is based on.
fn base(event: &Value, sha: &str, get: Get) -> Result<String, String> {
    let found = if event.get("pull_request").is_some() {
        // The event's base.sha can lag the branch; the checked-out merge
        // commit's first parent is what GitHub merged into.
        get(&format!("commits/{sha}"))?["parents"][0]["sha"].clone()
    } else if let Some(group) = event.get("merge_group") {
        // A group's parent can be an earlier queue group, without a baseline.
        let branch = group["base_ref"].as_str().unwrap_or("");
        let branch = branch.strip_prefix("refs/heads/").unwrap_or(branch);
        let head = group["head_sha"].as_str().unwrap_or("");
        let compared = get(&format!("compare/{branch}...{head}?per_page=1"))?;
        compared["merge_base_commit"]["sha"].clone()
    } else {
        sha.into()
    };
    let found = found.as_str().ok_or("GitHub names no base commit")?;
    Ok(found.to_owned())
}

/// The id of the run that stored `base`'s artifact.
fn wait(
    base: &str,
    artifact: &str,
    minutes: u32,
    get: Get,
    sleep: &mut dyn FnMut(Duration),
) -> Result<u64, String> {
    for _ in 0..minutes * TRIES_A_MINUTE {
        if let Some(id) = stored(base, artifact, get)? {
            println!("Using the screenshot baseline of {base}: run {id}");
            return Ok(id);
        }
        println!("Waiting for the screenshot baseline of {base}");
        sleep(RETRY);
    }
    Err(format!(
        "No screenshot baseline for {base} after {minutes} minutes. Run {WORKFLOW} \
         (Run workflow) on a branch at that commit, then rerun this check."
    ))
}

/// A finished, trusted run of exactly `base` whose artifact has not expired.
fn stored(base: &str, artifact: &str, get: Get) -> Result<Option<u64>, String> {
    // No status filter: status=success can omit a finished run.
    let query = format!("head_sha={base}&per_page=100");
    let runs = get(&format!("actions/workflows/{WORKFLOW}/runs?{query}"))?;
    for run in list(&runs, "workflow_runs")? {
        let trusted = TRUSTED_EVENTS.iter().any(|event| run["event"] == *event);
        let finished = run["status"] == "completed" && run["conclusion"] == "success";
        if run["head_sha"] != base || !trusted || !finished {
            continue;
        }
        let id = run["id"].as_u64().ok_or("a run has no id")?;
        let artifacts = get(&format!("actions/runs/{id}/artifacts?per_page=100"))?;
        let kept = |a: &Value| a["name"] == artifact && a["expired"] == false;
        if list(&artifacts, "artifacts")?.iter().any(kept) {
            return Ok(Some(id));
        }
    }
    Ok(None)
}

fn list<'a>(value: &'a Value, key: &str) -> Result<&'a Vec<Value>, String> {
    let list = value[key].as_array();
    list.ok_or_else(|| format!("GitHub answered without {key}"))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// A finished store run of the base commit, with `change` made to it.
    fn store(id: u64, change: Value) -> Value {
        let mut run = json!({
            "id": id, "head_sha": "base-sha", "event": "push",
            "status": "completed", "conclusion": "success",
        });
        for (key, value) in change.as_object().unwrap() {
            run[key] = value.clone();
        }
        run
    }

    /// What one search did.
    struct Search {
        result: Result<u64, String>,
        waits: Vec<Duration>,
        requests: Vec<String>,
    }

    /// Searches `batches` of runs, one per query. Every run but `other`'s
    /// holds the artifact.
    fn search(batches: &[Vec<Value>], other: (u64, Value)) -> Search {
        let (mut waits, mut requests, mut query) = (Vec::new(), Vec::new(), 0);
        let get: Get = &mut |path: &str| {
            requests.push(path.to_owned());
            if path.starts_with("actions/workflows/") {
                query += 1;
                return Ok(json!({ "workflow_runs": batches[query.min(batches.len()) - 1] }));
            }
            let kept = json!([{ "name": "screenshot", "expired": false }]);
            let is_other = path == format!("actions/runs/{}/artifacts?per_page=100", other.0);
            Ok(json!({ "artifacts": if is_other { &other.1 } else { &kept } }))
        };
        let result = wait("base-sha", "screenshot", 55, get, &mut |time| {
            waits.push(time)
        });
        Search {
            result,
            waits,
            requests,
        }
    }

    #[test]
    fn the_run_of_the_exact_commit_is_found_without_a_status_filter() {
        let found = search(&[vec![store(42, json!({}))]], (0, json!([])));
        assert_eq!(found.result, Ok(42));
        assert!(found.waits.is_empty());
        let path = "actions/workflows/screenshot_store.yml/runs?head_sha=base-sha&per_page=100";
        assert_eq!(found.requests[0], path);
    }

    #[test]
    fn another_commits_run_never_replaces_one_still_drawing() {
        let other = || store(90, json!({ "head_sha": "newer-sha" }));
        let drawing = store(42, json!({ "status": "in_progress", "conclusion": null }));
        let batches = [vec![other(), drawing], vec![other(), store(42, json!({}))]];
        let found = search(&batches, (0, json!([])));
        assert_eq!(found.result, Ok(42));
        assert_eq!(found.waits, [RETRY]);
        assert!(!found.requests.iter().any(|path| path.contains("runs/90")));
    }

    #[test]
    fn a_pull_requests_or_failed_run_is_never_a_baseline() {
        let runs = vec![
            store(50, json!({ "event": "pull_request" })),
            store(49, json!({ "conclusion": "failure" })),
            store(48, json!({ "event": "pull_request_target" })),
            store(47, json!({})),
        ];
        let found = search(&[runs], (0, json!([])));
        assert_eq!(found.result, Ok(47));
        assert_eq!(found.requests.len(), 2);
    }

    #[test]
    fn a_dispatched_run_replaces_an_expired_artifact() {
        let dispatched = store(49, json!({ "event": "workflow_dispatch" }));
        let expired = json!([{ "name": "screenshot", "expired": true }]);
        let found = search(&[vec![store(50, json!({})), dispatched]], (50, expired));
        assert_eq!(found.result, Ok(49));
        assert!(found.waits.is_empty());
    }

    #[test]
    fn a_run_without_the_artifact_stays_pending() {
        let logs = json!([{ "name": "logs", "expired": false }]);
        let batches = [vec![store(41, json!({}))], vec![store(42, json!({}))]];
        let found = search(&batches, (41, logs));
        assert_eq!(found.result, Ok(42));
        assert_eq!(found.waits.len(), 1);
    }

    #[test]
    fn the_timeout_names_the_commit_and_the_way_out() {
        let found = search(&[vec![]], (0, json!([])));
        let error = found.result.unwrap_err();
        assert!(error.contains("base-sha after 55 minutes"), "{error}");
        assert!(error.contains("Run screenshot_store.yml"), "{error}");
        let waited: Duration = found.waits.iter().sum();
        assert_eq!(waited, Duration::from_secs(55 * 60));
    }

    #[test]
    fn a_github_error_fails_at_once() {
        let mut waits = 0;
        let get: Get = &mut |_| Err("API unavailable".to_owned());
        let result = wait("base-sha", "screenshot", 55, get, &mut |_| waits += 1);
        assert_eq!((result, waits), (Err("API unavailable".to_owned()), 0));
    }

    #[test]
    fn the_base_is_what_github_merged_into() {
        let mut requests = Vec::new();
        let get: Get = &mut |path: &str| {
            requests.push(path.to_owned());
            Ok(json!({
                "parents": [{ "sha": "merge-parent" }, { "sha": "head" }],
                "merge_base_commit": { "sha": "group-base" },
            }))
        };
        // The event's own base may be stale, and a group's parent another group.
        let request = json!({ "pull_request": { "base": { "sha": "stale" } } });
        assert_eq!(base(&request, "merge", get), Ok("merge-parent".to_owned()));
        let group = json!({ "merge_group": {
            "base_ref": "refs/heads/master", "base_sha": "queued", "head_sha": "group",
        }});
        assert_eq!(base(&group, "group", get), Ok("group-base".to_owned()));
        assert_eq!(base(&json!({}), "pushed", get), Ok("pushed".to_owned()));
        let expected = ["commits/merge", "compare/master...group?per_page=1"];
        assert_eq!(requests, expected);
        let get: Get = &mut |_| Ok(json!({}));
        assert!(base(&request, "merge", get).is_err());
    }
}
