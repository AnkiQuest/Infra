// SPDX-License-Identifier: AGPL-3.0-or-later
//! Runs `gh` and `git`, or only prints what would run.

use std::path::Path;
use std::process::Command;

/// Whether commands that change something run.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Print what would change; read-only commands still run.
    DryRun,
    Apply,
}

/// Whether a command changes anything outside this machine's working tree.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    Read,
    Write,
}

/// Runs `program args` in `dir`, returning its standard output. A write in
/// dry-run mode is printed and returns an empty string.
pub fn run(
    mode: Mode,
    effect: Effect,
    dir: &Path,
    program: &str,
    args: &[&str],
) -> Result<String, String> {
    let line = format!("{program} {}", args.join(" "));
    if mode == Mode::DryRun && effect == Effect::Write {
        println!("would run: {line}");
        return Ok(String::new());
    }
    let output = Command::new(program)
        .args(args)
        .current_dir(dir)
        .output()
        .map_err(|e| format!("{line}: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "{line}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}
