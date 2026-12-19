//! The folder table: every tracked file has a row, each manifest uses only what its row allows, nothing names a path
//! outside the repository, and browser and shell scripts stay in `web/`, one at most.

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
const SCRIPT_FOLDER: &str = "web/";
const MOST_SCRIPTS: usize = 1;
const SCRIPT_EXTENSIONS: [&str; 9] = ["sh", "bash", "zsh", "js", "mjs", "cjs", "ts", "jsx", "tsx"];
const SHEBANG: &[u8] = b"#!";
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

fn scripts(repository: &Repository) -> Vec<Finding> {
    let scripts: Vec<&String> = repository.files().iter().filter(|path| is_script(repository, path)).collect();
    let in_web = scripts.iter().filter(|path| path.starts_with(SCRIPT_FOLDER)).count();
    let mut refused: Vec<Finding> = scripts
        .iter()
        .filter(|path| !path.starts_with(SCRIPT_FOLDER))
        .map(|path| Finding::new(path.as_str(), "a browser or shell script outside web/"))
        .collect();
    if in_web > MOST_SCRIPTS {
        refused.push(Finding::new(SCRIPT_FOLDER, format!("{in_web} scripts; at most {MOST_SCRIPTS}")));
    }
    refused
}

fn is_script(repository: &Repository, path: &str) -> bool {
    SCRIPT_EXTENSIONS.contains(&extension(path)) || repository.read(path).is_ok_and(|bytes| bytes.starts_with(SHEBANG))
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
        assert!(refusal(&table(), "spec/bsc", &Use::Rattle("antt/port/seplogic".into())).is_some());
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
    fn refuses_a_file_whose_folder_has_no_row() {
        let files = vec!["README.md".to_owned(), "kit/cli/main.rt".to_owned(), "spec/a.antt".to_owned()];
        assert_eq!(unlisted(&table(), &files), vec![Finding::new("kit/cli/main.rt", "its folder has no row in the table of who may use what")]);
    }
}
