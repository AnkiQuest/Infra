//! The CI checks and downloads AnkiQuest repositories share. Every command
//! runs at the root of the repository it works on.

use std::process::ExitCode;

mod art;
mod baseline;
mod config;
mod files;
mod github;
mod guard;
mod server;
mod workflows;
mod zip;

const USAGE: &str = "usage: ankiquest-ci <command>
  art [--pin <file>] --out <folder> <asset>...
      Download pinned AnkiQuest-Art assets, check their SHA-256, unpack zips.
  server-data [--ref <ref> | --from <checkout>]
      Copy AnkiQuest-Server's JSON data as .github/ankiquest-ci.yml says.
  art-guard <folder>...
      Fail on companion pictures committed in these folders.
  screenshot-baseline --artifact <name> --minutes <n>
      Find the screenshot_store.yml run of the base commit.
  workflows
      Check the workflows against the rules in AGENTS.md.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let (command, rest) = args.split_first().ok_or(USAGE)?;
    match command.as_str() {
        "art" => {
            let (options, assets) = parse(rest, &["--pin", "--out"])?;
            let out = options.get("--out").ok_or(USAGE)?;
            let pin = options.get("--pin").unwrap_or(art::PIN);
            if assets.is_empty() {
                return Err(USAGE.to_owned());
            }
            stage(pin, out, &assets)
        }
        "server-data" => {
            let (options, none) = parse(rest, &["--ref", "--from"])?;
            empty(&none)?;
            let source = match (options.get("--from"), options.get("--ref")) {
                (Some(from), None) => server::Source::Checkout(from.into()),
                (None, name) => server::Source::Ref(name.unwrap_or(server::BRANCH).to_owned()),
                _ => return Err(USAGE.to_owned()),
            };
            let config = config::read()?;
            server::fetch(".".as_ref(), &config.server_data, &source)?;
            match config.test_art {
                Some(art) => stage(art::PIN, &art.to, &art.assets),
                None => Ok(()),
            }
        }
        "art-guard" if !rest.is_empty() => guard::run(".".as_ref(), rest),
        "screenshot-baseline" => {
            let (options, none) = parse(rest, &["--artifact", "--minutes"])?;
            empty(&none)?;
            let artifact = options.get("--artifact").ok_or(USAGE)?;
            let minutes = options.get("--minutes").and_then(|text| text.parse().ok());
            baseline::run(artifact, minutes.ok_or(USAGE)?)
        }
        "workflows" => empty(rest).and_then(|()| workflows::run(&config::read()?)),
        _ => Err(USAGE.to_owned()),
    }
}

fn stage(pin: &str, out: &str, assets: &[String]) -> Result<(), String> {
    art::stage(pin.as_ref(), ".".as_ref(), out, assets, art::curl)
}

/// The values given for each option.
struct Options<'a>(Vec<(&'a str, &'a str)>);

impl<'a> Options<'a> {
    fn get(&self, name: &str) -> Option<&'a str> {
        let found = self.0.iter().find(|(option, _)| *option == name);
        found.map(|(_, value)| *value)
    }
}

/// Splits `args` into the `known` options, each with a value, and the rest.
fn parse<'a>(args: &'a [String], known: &[&str]) -> Result<(Options<'a>, Vec<String>), String> {
    let mut options = Vec::new();
    let mut rest = Vec::new();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if known.contains(&arg.as_str()) {
            let value = args.next().ok_or(USAGE)?;
            options.push((arg.as_str(), value.as_str()));
        } else if arg.starts_with('-') {
            return Err(USAGE.to_owned());
        } else {
            rest.push(arg.clone());
        }
    }
    Ok((Options(options), rest))
}

fn empty(args: &[String]) -> Result<(), String> {
    match args {
        [] => Ok(()),
        _ => Err(USAGE.to_owned()),
    }
}
