//! The folder table: every tracked file has a row, each manifest uses only what its row allows, nothing names a path
//! outside the repository, one browser script at most stays in `web/`, and strict Bash stays where Rattle is built.

mod json;
mod manifest;
mod table;

use std::ffi::OsStr;
use std::path::Path;

use crate::outcome::{Finding, Outcome};
use crate::repository::Repository;
use manifest::Use;
use table::{Table, with_slash};

const DESIGN: &str = "docs/design.md";
const ANTT_PROJECT: &str = "antt-project.json";
const BAZEL_BUILD: &str = "BUILD.bazel";
const CARGO_MANIFEST: &str = "Cargo.toml";
const BROWSER_SCRIPT_FOLDER: &str = "web/";
const MOST_BROWSER_SCRIPTS: usize = 1;
const BROWSER_SCRIPT_EXTENSIONS: [&str; 6] = ["js", "mjs", "cjs", "ts", "jsx", "tsx"];
const SHELL_SCRIPT_FOLDERS: [&str; 2] = ["toolchain/", "compiler/export/"];
const SHELL_SCRIPT_EXTENSIONS: [&str; 3] = ["sh", "bash", "zsh"];
const SHEBANG: &str = "#!";
const BASH: &str = "bash";
const STRICT_MODE: &str = "set -euo pipefail";
const JUDGED_EXTENSIONS: [&str; 2] = ["antt", "rt"];

/// Runs the check against the table of the design page.
pub fn run(repository: &Repository) -> Outcome {
    let table = match repository.read_text(DESIGN).map_err(|error| error.to_string()).and_then(|design| {
        Table::parse(&design).map_err(|error| error.to_string())
    }) {
        Ok(table) => table,
        Err(reason) => return Outcome::skipped(reason),
    };
    let mut refused = unlisted(&table, repository.files());
    refused.extend(scripts(repository));
    refused.extend(unjudged(repository));
    refused.extend(manifests(&table, repository));
    Outcome::refusing(refused)
}

fn unlisted(table: &Table, files: &[String]) -> Vec<Finding> {
    files
        .iter()
        .filter(|path| path.contains('/') && table.row_of(path).is_none())
        .map(|path| Finding::new(path, "its folder has no row in the table of who may use what"))
        .collect()
}

#[derive(Debug, PartialEq, Eq)]
enum Script {
    Browser,
    Shell,
}

fn scripts(repository: &Repository) -> Vec<Finding> {
    let mut refused = Vec::new();
    let mut browser_scripts = 0;
    for path in repository.files() {
        let bytes = match repository.read(path) {
            Ok(bytes) => bytes,
            Err(error) => {
                refused.push(Finding::new(path, format!("can't be read: {error}")));
                continue;
            }
        };
        let text = String::from_utf8_lossy(&bytes);
        match script_kind(path, &text) {
            Some(Script::Browser) if path.starts_with(BROWSER_SCRIPT_FOLDER) => browser_scripts += 1,
            Some(Script::Browser) => refused.push(Finding::new(path, "a browser script outside web/")),
            Some(Script::Shell) => {
                refused.extend(shell_problem(path, &text).map(|problem| Finding::new(path, problem)));
            }
            None => {}
        }
    }
    if browser_scripts > MOST_BROWSER_SCRIPTS {
        let problem = format!("{browser_scripts} browser scripts; at most {MOST_BROWSER_SCRIPTS}");
        refused.push(Finding::new(BROWSER_SCRIPT_FOLDER, problem));
    }
    refused
}

fn script_kind(path: &str, text: &str) -> Option<Script> {
    let extension = extension(path);
    if BROWSER_SCRIPT_EXTENSIONS.contains(&extension) {
        Some(Script::Browser)
    } else if SHELL_SCRIPT_EXTENSIONS.contains(&extension) || text.starts_with(SHEBANG) {
        Some(Script::Shell)
    } else {
        None
    }
}

fn shell_problem(path: &str, text: &str) -> Option<String> {
    if !SHELL_SCRIPT_FOLDERS.iter().any(|folder| path.starts_with(folder)) {
        return Some(format!("a shell script outside {}", SHELL_SCRIPT_FOLDERS.join(" and ")));
    }
    let shebang = text.lines().next().filter(|line| line.starts_with(SHEBANG));
    if shebang.is_some_and(|line| !line.trim_end().ends_with(BASH)) {
        return Some("a shell script whose shebang does not run Bash".to_owned());
    }
    let strict = text.lines().any(|line| line.trim() == STRICT_MODE);
    (!strict).then(|| format!("a shell script without the line `{STRICT_MODE}`"))
}

/// AnTT and Rattle files with no project file or build file above them, so their dependencies can't be read.
fn unjudged(repository: &Repository) -> Vec<Finding> {
    repository
        .files()
        .iter()
        .filter(|path| JUDGED_EXTENSIONS.contains(&extension(path)))
        .filter(|path| nearest_manifest(repository, path).is_none())
        .map(|path| Finding::new(path, "no project file or build file above it says what it may use"))
        .collect()
}

fn extension(path: &str) -> &str {
    Path::new(path).extension().and_then(OsStr::to_str).unwrap_or_default()
}

fn nearest_manifest(repository: &Repository, path: &str) -> Option<String> {
    let mut folder = Path::new(path).parent();
    while let Some(current) = folder.and_then(Path::to_str) {
        for name in [ANTT_PROJECT, BAZEL_BUILD] {
            let candidate = if current.is_empty() { name.to_owned() } else { format!("{current}/{name}") };
            if repository.tracks(&candidate) {
                return Some(candidate);
            }
        }
        folder = folder.and_then(Path::parent);
    }
    None
}

fn manifests(table: &Table, repository: &Repository) -> Vec<Finding> {
    let mut refused = Vec::new();
    for path in repository.files() {
        let (folder, name) = path.rsplit_once('/').unwrap_or(("", path.as_str()));
        if ![ANTT_PROJECT, BAZEL_BUILD, CARGO_MANIFEST].contains(&name) {
            continue;
        }
        match repository.read_text(path).map_err(|error| error.to_string()).and_then(|text| uses(folder, name, &text)) {
            Ok(uses) => refused.extend(
                uses.iter().filter_map(|used| refusal(table, folder, used)).map(|problem| Finding::new(path, problem)),
            ),
            Err(error) => refused.push(Finding::new(path, format!("its dependencies can't be read: {error}"))),
        }
    }
    refused
}

fn uses(folder: &str, name: &str, text: &str) -> Result<Vec<Use>, String> {
    match name {
        ANTT_PROJECT => manifest::antt_project(folder, text).map_err(|error| error.to_string()),
        BAZEL_BUILD => Ok(manifest::bazel_build(folder, text)),
        _ => Ok(manifest::cargo(folder, text)),
    }
}

fn refusal(table: &Table, folder: &str, used: &Use) -> Option<String> {
    let (own, row) = table.row_of(&with_slash(folder))?;
    match used {
        Use::Ours(target) => {
            let allowed = table.row_of(&with_slash(target)).is_some_and(|(target_row, _)| row.may_use_ours(own, target_row));
            (!allowed).then(|| format!("uses {target}, which the row of {own} does not allow"))
        }
        Use::Rattle(path) => (!row.may_use_rattle(path)).then(|| format!("uses Rattle's {path}, which the row of {own} does not name")),
        Use::Outside(path) => Some(format!("names {path}, outside the repository")),
        Use::Foreign(label) => Some(format!("uses {label}, which is neither ours nor Rattle's")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESIGN: &str = "## Who may use what\n\n| Folder | May use, of ours | May use, from Rattle's repository |\n|---|---|---|\n| `spec/` | nothing | `rattle/logic/` |\n| `programs/` | `spec/` | `rattle/library/core/` |\n| `compiler/` | nothing | nothing |\n| `compiler/proof/` | `compiler/` | nothing |\n";

    fn table() -> Table {
        Table::parse(DESIGN).unwrap()
    }

    #[test]
    fn allows_a_folder_the_row_names() {
        assert_eq!(refusal(&table(), "programs/counter", &Use::Ours("spec/bsc".into())), None);
        assert_eq!(refusal(&table(), "programs/counter", &Use::Rattle("rattle/library/core".into())), None);
    }

    #[test]
    fn refuses_a_folder_the_row_does_not_name() {
        assert!(refusal(&table(), "spec/bsc", &Use::Ours("programs/counter".into())).is_some());
        assert!(refusal(&table(), "spec/bsc", &Use::Rattle("rattle/library/std".into())).is_some());
    }

    #[test]
    fn refuses_a_compiler_that_leans_on_its_own_proof() {
        assert!(refusal(&table(), "compiler/select", &Use::Ours("compiler/proof".into())).is_some());
        assert_eq!(refusal(&table(), "compiler/proof", &Use::Ours("compiler/isa".into())), None);
    }

    #[test]
    fn refuses_a_path_outside_and_a_foreign_module() {
        assert!(refusal(&table(), "spec", &Use::Outside("/x".into())).is_some());
        assert!(refusal(&table(), "spec", &Use::Foreign("@other//x".into())).is_some());
    }

    #[test]
    fn the_design_page_allows_what_the_code_uses() {
        let design = Table::parse(include_str!("../../../docs/design.md")).unwrap();
        for (folder, rattle) in [
            ("spec/bsc", "antt/lib/native"),
            ("spec/bsc", "antt/port/seplogic"),
            ("spec/bsc", "rattle/logic/semantics/language"),
            ("spec/evm", "antt/lib"),
            ("compiler/select", "rattle/library/std"),
            ("kit/rpc", "rattle/library/std"),
            ("library/abi", "rattle/library/alloc"),
            ("library/bsc", "rattle/library/core"),
            ("programs/token", "rattle/library/alloc"),
        ] {
            assert_eq!(refusal(&design, folder, &Use::Rattle(rattle.into())), None, "{folder} using {rattle}");
        }
        assert_eq!(refusal(&design, "programs/token", &Use::Ours("spec".into())), None);
        assert!(refusal(&design, "programs/token", &Use::Rattle("rattle/library/std".into())).is_some());
        assert!(refusal(&design, "library/abi", &Use::Rattle("rattle/library/std".into())).is_some());
    }

    #[test]
    fn tells_browser_scripts_from_shell_scripts() {
        assert_eq!(script_kind("web/app.js", "const A = 1;"), Some(Script::Browser));
        assert_eq!(script_kind("toolchain/lib.sh", "set -euo pipefail"), Some(Script::Shell));
        assert_eq!(script_kind("toolchain/fetch-rattle", "#!/usr/bin/env bash"), Some(Script::Shell));
        assert_eq!(script_kind("toolchain/Dockerfile", "FROM debian"), None);
    }

    #[test]
    fn allows_strict_bash_where_rattle_is_built() {
        assert_eq!(shell_problem("toolchain/build-antt", "#!/usr/bin/env bash\nset -euo pipefail\n"), None);
        assert_eq!(shell_problem("compiler/export/export.sh", "#!/bin/bash\n\nset -euo pipefail\n"), None);
        assert_eq!(shell_problem("toolchain/lib.sh", "# Shared.\nset -euo pipefail\n"), None);
    }

    #[test]
    fn refuses_shell_elsewhere_or_without_strict_bash() {
        assert!(shell_problem("web/start.sh", "#!/bin/bash\nset -euo pipefail\n").is_some());
        assert!(shell_problem("toolchain/build-antt", "#!/bin/sh\nset -euo pipefail\n").is_some());
        assert!(shell_problem("compiler/export/front-only.sh", "#!/bin/bash\nexec antt\n").is_some());
    }

    #[test]
    fn refuses_a_file_whose_folder_has_no_row() {
        let files = vec!["README.md".to_owned(), "kit/cli/main.rt".to_owned(), "spec/a.antt".to_owned()];
        assert_eq!(unlisted(&table(), &files), vec![Finding::new("kit/cli/main.rt", "its folder has no row in the table of who may use what")]);
    }
}
