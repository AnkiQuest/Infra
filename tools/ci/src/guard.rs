//! Companion pictures live in AnkiQuest-Art and are never committed
//! elsewhere; builds take them from the pinned release.

use std::path::Path;
use std::process::Command;

use regex::Regex;

/// The names AnkiQuest-Art's exporter gives companion pictures: a prefix per
/// companion (Bluma's launcher icons are `cow_*`) or the duo's. A committed
/// copy may carry a hyphenated suffix too.
const PICTURE: &str = concat!(
    "^(?:.*/)?(?:aki|ankilope|anki_tan|bluma|cow|duo)_[a-z0-9_]+",
    r"(?:-[a-z0-9_-]+)?\.(?:webp|png|jpe?g)$"
);

/// Fails on companion pictures tracked in `folders`.
pub fn run(root: &Path, folders: &[String]) -> Result<(), String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["ls-files", "-z", "--"])
        .args(folders)
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }

    // A folder that moved would leave nothing to look at.
    let tracked = String::from_utf8_lossy(&output.stdout);
    if tracked.is_empty() {
        return Err(format!("no tracked files in {}", folders.join(", ")));
    }
    let found = pictures(tracked.split_terminator('\0'));
    match found.is_empty() {
        true => Ok(()),
        false => Err(format!(
            "Committed companion pictures; they come from the pinned AnkiQuest-Art release:\n{}",
            found.join("\n")
        )),
    }
}

fn pictures<'a>(paths: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let picture = Regex::new(PICTURE).expect("a valid expression");
    paths.filter(|path| picture.is_match(path)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_companion_is_found_and_nothing_else() {
        let bad = [
            "res/drawable-nodpi/aki_happy.webp",
            "ankilope_face.png",
            "anki_tan_neglected-three-blue-stars.webp",
            "docs/bluma_fire_2.jpeg",
            "cow_icon.jpg",
            "duo_friends.png",
        ];
        let good = [
            "res/drawable/aki_icon.xml",
            "akita_dog.png",
            "face.png",
            "docs/aki_happy.webp.txt",
            "aki_happy/other.png",
        ];
        assert_eq!(pictures(bad.into_iter().chain(good)), bad);
    }
}
