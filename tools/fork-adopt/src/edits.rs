// SPDX-License-Identifier: AGPL-3.0-or-later
//! The text edits that register a fork in Infra. Each finds its place from the
//! third-party list in `agents/shared.md`, so a new fork lands after the last
//! one, and refuses a fork that is already there.

use crate::fork::{Fork, ORG};

/// Where the third-party list starts and ends in `agents/shared.md`.
const THIRD_PARTY_START: &str = "- **Third-party app forks** (";
const THIRD_PARTY_END: &str = "): ";

/// The diagram's arrow starts at this column; longer names get two spaces.
const ARROW_COLUMN: usize = 32;

/// The third-party forks `shared.md` lists, as `AnkiQuest/name`.
pub fn third_party(shared: &str) -> Result<Vec<String>, String> {
    let line = shared
        .lines()
        .find(|line| line.starts_with(THIRD_PARTY_START))
        .ok_or("agents/shared.md has no third-party fork list")?;
    let list = &line[THIRD_PARTY_START.len()..];
    let end = list
        .find(THIRD_PARTY_END)
        .ok_or("the third-party list doesn't close")?;
    Ok(list[..end].split(", ").map(str::to_string).collect())
}

/// Inserts `new` after the first line containing `anchor`.
fn insert_after(text: &str, anchor: &str, new: &str) -> Result<String, String> {
    let mut out = String::with_capacity(text.len() + new.len() + 1);
    let mut done = false;
    for line in text.split_inclusive('\n') {
        out.push_str(line);
        if !done && line.contains(anchor) {
            out.push_str(new);
            out.push('\n');
            done = true;
        }
    }
    if !done {
        return Err(format!("no line with {anchor:?}"));
    }
    Ok(out)
}

fn refuse_twice(text: &str, fork: &Fork, file: &str) -> Result<(), String> {
    if text.contains(&format!("{}\"", fork.full())) || text.contains(&format!("{} ", fork.full())) {
        return Err(format!("{file} already lists {}", fork.full()));
    }
    Ok(())
}

/// `sync/forks.json`: the fork and its upstream branch, after the last third-party fork.
pub fn forks_json(text: &str, fork: &Fork, last: &str) -> Result<String, String> {
    refuse_twice(text, fork, "sync/forks.json")?;
    let entry = format!(
        r#"  {{ "fork": "{}", "upstream": "{}", "upstream_branch": "{}" }},"#,
        fork.full(),
        fork.upstream,
        fork.upstream_branch
    );
    insert_after(text, &format!("\"fork\": \"{last}\""), &entry)
}

/// `sync/README.md`: the fork's row in the table.
pub fn sync_readme(text: &str, fork: &Fork, last: &str) -> Result<String, String> {
    refuse_twice(text, fork, "sync/README.md")?;
    let row = format!(
        "| {} | {} `{}` |",
        fork.full(),
        fork.upstream,
        fork.upstream_branch
    );
    insert_after(text, &format!("| {last} |"), &row)
}

/// `.github/workflows/agents.yml`: the fork in `TARGETS`, so it gets its `AGENTS.md`.
pub fn agents_targets(text: &str, fork: &Fork, last: &str) -> Result<String, String> {
    refuse_twice(text, fork, ".github/workflows/agents.yml")?;
    insert_after(
        text,
        &format!("\"{last}\","),
        &format!("      \"{}\",", fork.full()),
    )
}

/// `agents/shared.md`: the repository table, the diagram and the third-party list.
pub fn shared(text: &str, fork: &Fork, last: &str) -> Result<String, String> {
    let name = |full: &str| full.trim_start_matches(&format!("{ORG}/")).to_string();
    let row = format!("| {} | {} | {} |", fork.repo, fork.upstream, fork.purpose);
    let text = insert_after(text, &format!("| {} |", name(last)), &row)?;

    let arrow = format!("--pr-->  {}/{} master", ORG, fork.repo);
    let line = if fork.upstream.len() < ARROW_COLUMN - 1 {
        format!("{:<width$}{arrow}", fork.upstream, width = ARROW_COLUMN)
    } else {
        format!("{}  {arrow}", fork.upstream)
    };
    let text = insert_after(&text, &format!("--pr-->  {last} master"), &line)?;

    let old = format!("{last}{THIRD_PARTY_END}");
    let new = format!("{last}, {}{THIRD_PARTY_END}", fork.full());
    if !text.contains(&old) {
        return Err("the third-party list doesn't end with the last fork".into());
    }
    Ok(text.replacen(&old, &new, 1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::licence::Ours;

    fn fork() -> Fork {
        Fork {
            upstream: "someone/Cards".into(),
            upstream_branch: "main".into(),
            upstream_spdx: "MIT".into(),
            repo: "Cards".into(),
            app: "Cards".into(),
            build: crate::fork::Build::Gradle(".".into()),
            purpose: "Cards on a watch.".into(),
            ours: Ours::Agpl,
        }
    }

    const SHARED: &str = "| Repository | Upstream | Purpose |\n\
| garmanki | sypianski/garmanki | Garmin. |\n\
| Infra | none | Infra. |\n\
```\n\
sypianski/garmanki              --pr-->  AnkiQuest/garmanki master\n\
```\n\
- **Third-party app forks** (AnkiQuest/ankidroid-mcp, AnkiQuest/garmanki): `master` is ours.\n";

    #[test]
    fn reads_the_third_party_list() {
        assert_eq!(
            third_party(SHARED).unwrap(),
            ["AnkiQuest/ankidroid-mcp", "AnkiQuest/garmanki"]
        );
    }

    #[test]
    fn adds_the_fork_to_shared() {
        let out = shared(SHARED, &fork(), "AnkiQuest/garmanki").unwrap();
        assert!(out.contains("| garmanki | sypianski/garmanki | Garmin. |\n| Cards | someone/Cards | Cards on a watch. |\n| Infra"));
        assert!(out.contains(
            "master\nsomeone/Cards                   --pr-->  AnkiQuest/Cards master\n```"
        ));
        assert!(out.contains("(AnkiQuest/ankidroid-mcp, AnkiQuest/garmanki, AnkiQuest/Cards): "));
    }

    #[test]
    fn long_upstream_names_get_two_spaces() {
        let mut long = fork();
        long.upstream = "a-very-long-owner/a-very-long-repository".into();
        let out = shared(SHARED, &long, "AnkiQuest/garmanki").unwrap();
        assert!(
            out.contains(
                "a-very-long-owner/a-very-long-repository  --pr-->  AnkiQuest/Cards master"
            )
        );
    }

    #[test]
    fn adds_the_fork_to_sync_and_agents() {
        let json = "[\n  { \"fork\": \"AnkiQuest/garmanki\", \"upstream\": \"x/y\", \"upstream_branch\": \"master\" },\n  { \"fork\": \"AnkiQuest/z\" }\n]\n";
        let out = forks_json(json, &fork(), "AnkiQuest/garmanki").unwrap();
        assert!(out.contains("master\" },\n  { \"fork\": \"AnkiQuest/Cards\", \"upstream\": \"someone/Cards\", \"upstream_branch\": \"main\" },\n  { \"fork\": \"AnkiQuest/z\""));
        assert!(
            forks_json(&out, &fork(), "AnkiQuest/garmanki").is_err(),
            "a second run refuses"
        );

        let targets = "      \"AnkiQuest/garmanki\",\n      \"AnkiQuest/Infra\"\n";
        let out = agents_targets(targets, &fork(), "AnkiQuest/garmanki").unwrap();
        assert_eq!(
            out,
            "      \"AnkiQuest/garmanki\",\n      \"AnkiQuest/Cards\",\n      \"AnkiQuest/Infra\"\n"
        );

        let readme = "| AnkiQuest/garmanki | sypianski/garmanki `master` |\n";
        let out = sync_readme(readme, &fork(), "AnkiQuest/garmanki").unwrap();
        assert!(out.ends_with("| AnkiQuest/Cards | someone/Cards `main` |\n"));
    }
}
