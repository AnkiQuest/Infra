// SPDX-License-Identifier: AGPL-3.0-or-later
//! What the tool knows about the fork it adopts.

use crate::licence::Ours;

pub const ORG: &str = "AnkiQuest";

pub struct Fork {
    /// Upstream's `owner/name`.
    pub upstream: String,
    /// Upstream's default branch.
    pub upstream_branch: String,
    /// Upstream's licence, as GitHub reports it.
    pub upstream_spdx: String,
    /// The fork's name in the organization: upstream's name.
    pub repo: String,
    /// The app's name in the APK name `AnkiQuest-<app>`.
    pub app: String,
    /// How the app builds.
    pub build: Build,
    /// One sentence on what the app does, for the repository table.
    pub purpose: String,
    pub ours: Ours,
}

/// How the app builds, which picks the shared workflows' build and the dev shell.
#[derive(Clone, Debug, PartialEq)]
pub enum Build {
    /// A Gradle app: the folder with `gradlew`, relative to the repository
    /// root; `.` for the root.
    Gradle(String),
    /// A Flutter app: `pubspec.yaml` at the root, the Android project in `android/`.
    Flutter,
}

impl Build {
    /// The folder the build runs in, relative to the repository root.
    pub fn dir(&self) -> &str {
        match self {
            Build::Gradle(dir) => dir,
            Build::Flutter => ".",
        }
    }
}

impl Fork {
    pub fn full(&self) -> String {
        format!("{ORG}/{}", self.repo)
    }
}
