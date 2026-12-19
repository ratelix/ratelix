//! What a project file, a Bazel build file or a Cargo manifest says its folder uses.

use super::json::{self, JsonError};

const RATTLE_CHECKOUT: &str = "toolchain/rattle/";
const RATTLE_MODULE: &str = "@rattle//";
const RATTLE_MODULE_FOLDER: &str = "rattle/";
const OUR_LABEL: &str = "//";
const LOGIC_ATTRIBUTE: &str = "logic";

/// One thing a manifest uses.
#[derive(Debug, PartialEq, Eq)]
pub enum Use {
    /// A folder of this repository, relative to its root.
    Ours(String),
    /// A path in the pinned Rattle repository.
    Rattle(String),
    /// A path that leaves the repository.
    Outside(String),
    /// A Bazel module that is neither ours nor Rattle.
    Foreign(String),
}

/// The mounts and source folder of the AnTT project file in `folder`.
pub fn antt_project(folder: &str, text: &str) -> Result<Vec<Use>, JsonError> {
    let project = json::parse(text)?;
    let mounts = project.get("mounts").and_then(json::Json::entries).unwrap_or_default();
    let paths = mounts.iter().filter_map(|(_, path)| path.as_text()).chain(project.get("src").and_then(json::Json::as_text));
    Ok(paths.map(|path| resolve(folder, path)).collect())
}

/// The dependencies that the `deps` lists and `logic` labels of a Bazel build file name.
pub fn bazel_build(folder: &str, text: &str) -> Vec<Use> {
    deps_lists(text)
        .flat_map(quoted_strings)
        .chain(attribute_labels(text, LOGIC_ATTRIBUTE))
        .map(|label| bazel_label(folder, label))
        .collect()
}

/// The paths of a Cargo manifest's path dependencies, patches and workspace members.
pub fn cargo(folder: &str, text: &str) -> Vec<Use> {
    let mut section = "";
    let mut uses = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') && !line.starts_with("[[") {
            section = line.trim_matches(['[', ']']);
            continue;
        }
        let names_paths = section.contains("dependencies") || section.starts_with("patch");
        if names_paths && let Some(path) = path_value(line) {
            uses.push(resolve(folder, path));
        }
        if section == "workspace" && (line.starts_with("members") || line.starts_with('"')) {
            uses.extend(quoted_strings(line).map(|member| resolve(folder, member.trim_end_matches("/*"))));
        }
    }
    uses
}

fn path_value(line: &str) -> Option<&str> {
    let start = line.find("path")?;
    let rest = line[start + "path".len()..].trim_start().strip_prefix('=')?;
    quoted_strings(rest).next()
}

fn deps_lists(text: &str) -> impl Iterator<Item = &str> {
    text.match_indices("deps").filter_map(move |(start, _)| {
        let rest = text[start + "deps".len()..].trim_start().strip_prefix('=')?.trim_start().strip_prefix('[')?;
        rest.split_once(']').map(|(list, _)| list)
    })
}

fn attribute_labels<'a>(text: &'a str, attribute: &'static str) -> impl Iterator<Item = &'a str> {
    text.match_indices(attribute).filter_map(move |(start, _)| {
        if text[..start].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_') {
            return None;
        }
        let rest = text[start + attribute.len()..].trim_start().strip_prefix('=')?.trim_start().strip_prefix('"')?;
        rest.split_once('"').map(|(label, _)| label)
    })
}

fn quoted_strings(text: &str) -> impl Iterator<Item = &str> {
    text.split('"').skip(1).step_by(2)
}

fn bazel_label(folder: &str, label: &str) -> Use {
    if let Some(rattle) = label.strip_prefix(RATTLE_MODULE) {
        return Use::Rattle(format!("{RATTLE_MODULE_FOLDER}{}", package(rattle)));
    }
    if let Some(ours) = label.strip_prefix(OUR_LABEL) {
        return Use::Ours(package(ours).to_owned());
    }
    if label.starts_with(':') {
        return Use::Ours(folder.to_owned());
    }
    Use::Foreign(label.to_owned())
}

fn package(label: &str) -> &str {
    label.split_once(':').map_or(label, |(package, _)| package)
}

/// Resolves `relative` against `folder`, both relative to the repository's root, without touching the disk.
pub fn resolve(folder: &str, relative: &str) -> Use {
    if relative.starts_with('/') {
        return Use::Outside(relative.to_owned());
    }
    let mut parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    for part in relative.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if parts.pop().is_none() {
                    return Use::Outside(format!("{folder}/{relative}"));
                }
            }
            _ => parts.push(part),
        }
    }
    let path = parts.join("/");
    match format!("{path}/").strip_prefix(RATTLE_CHECKOUT) {
        Some(inside) => Use::Rattle(inside.trim_end_matches('/').to_owned()),
        None => Use::Ours(path),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_project_file_s_mounts() {
        let text = r#"{"name": "B", "mounts": {"E": "../evm", "std": "../../toolchain/rattle/antt/lib", "X": "../../../x"}}"#;
        assert_eq!(
            antt_project("spec/bsc", text).unwrap(),
            vec![Use::Ours("spec/evm".into()), Use::Rattle("antt/lib".into()), Use::Outside("spec/bsc/../../../x".into())]
        );
    }

    #[test]
    fn reads_the_deps_of_a_build_file() {
        let text = "load(\"@rattle//bazel:rules.bzl\", \"rattle_library\")\nrattle_library(\n    name = \"c\",\n    deps = [\n        \"//library/abi\",\n        \"@rattle//library/alloc\",\n        \":local\",\n        \"@other//x\",\n    ],\n)\n";
        assert_eq!(
            bazel_build("programs/c", text),
            vec![
                Use::Ours("library/abi".into()),
                Use::Rattle("rattle/library/alloc".into()),
                Use::Ours("programs/c".into()),
                Use::Foreign("@other//x".into()),
            ]
        );
    }

    #[test]
    fn reads_the_logic_a_build_file_names() {
        let text = "load(\"@rattle//bazel:proofs.bzl\", \"rattle_logic\")\nrattle_logic(name = \"logic\")\nrattle_library(\n    name = \"c\",\n    logic = \"//spec:logic\",\n    proof_logic = \"//x\",\n)\n";
        assert_eq!(bazel_build("programs/c", text), vec![Use::Ours("spec".into())]);
    }

    #[test]
    fn reads_a_cargo_manifest_s_paths() {
        let text = "[workspace]\nmembers = [\"check-all\"]\n\n[dependencies]\nlocal = { path = \"../kit\" }\nserde = \"1\"\n\n[patch.crates-io]\nx = { path = \"/abs\" }\n";
        assert_eq!(
            cargo("tools", text),
            vec![Use::Ours("tools/check-all".into()), Use::Ours("kit".into()), Use::Outside("/abs".into())]
        );
    }

    #[test]
    fn resolves_a_path_that_leaves_the_repository() {
        assert!(matches!(resolve("a", "../../b"), Use::Outside(_)));
    }
}
