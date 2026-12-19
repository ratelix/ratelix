//! The table of who may use what, read from the design page.

use std::fmt;

const SECTION: &str = "## Who may use what";
const HEADER_START: &str = "| Folder";
const NOTHING: &str = "nothing";
const SAME_ROW: &str = "these";

/// The table's rows.
#[derive(Debug, PartialEq, Eq)]
pub struct Table {
    rows: Vec<Row>,
}

/// One row: its folders, the folders of ours they may use, and the paths in Rattle's repository they may use.
#[derive(Debug, PartialEq, Eq)]
pub struct Row {
    folders: Vec<String>,
    ours: Vec<String>,
    rattle: Vec<String>,
}

/// Why the table could not be read.
#[derive(Debug, PartialEq, Eq)]
pub struct TableError(String);

impl fmt::Display for TableError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "the table of who may use what can't be read: {}", self.0)
    }
}

impl Table {
    /// Reads the table from the text of the design page.
    pub fn parse(design: &str) -> Result<Self, TableError> {
        let lines = design.lines().skip_while(|line| line.trim() != SECTION).skip_while(|line| !line.starts_with(HEADER_START));
        let rows: Vec<Row> = lines
            .skip(2)
            .take_while(|line| line.starts_with('|'))
            .map(Row::parse)
            .collect::<Result<_, _>>()?;
        if rows.is_empty() {
            return Err(TableError(format!("no rows under {SECTION}")));
        }
        Ok(Self { rows })
    }

    /// The longest folder of the table that holds `path`, and its row.
    pub fn row_of(&self, path: &str) -> Option<(&str, &Row)> {
        self.rows
            .iter()
            .flat_map(|row| row.folders.iter().map(move |folder| (folder.as_str(), row)))
            .filter(|(folder, _)| path.starts_with(folder))
            .max_by_key(|(folder, _)| folder.len())
    }
}

impl Row {
    fn parse(line: &str) -> Result<Self, TableError> {
        let cells: Vec<&str> = line.trim().trim_matches('|').split('|').map(str::trim).collect();
        let [folders, ours, rattle] = cells.as_slice() else {
            return Err(TableError(format!("a row without three cells: {line}")));
        };
        let folders = quoted(folders);
        if folders.is_empty() {
            return Err(TableError(format!("a row that names no folder: {line}")));
        }
        let ours = if ours.contains(SAME_ROW) { folders.clone() } else { allowed(ours, line)? };
        let rattle = allowed(rattle, line)?;
        Ok(Self { folders, ours, rattle })
    }

    /// Whether a file of this row's folder `own` may use a file whose own table folder is `target`.
    pub fn may_use_ours(&self, own: &str, target: &str) -> bool {
        own == target || self.ours.iter().any(|folder| folder == target)
    }

    /// Whether this row may use `path` in Rattle's repository.
    pub fn may_use_rattle(&self, path: &str) -> bool {
        let path = with_slash(path);
        self.rattle.iter().any(|allowed| path.starts_with(allowed.as_str()))
    }
}

/// `path` with one `/` at its end, as the table writes folders.
pub fn with_slash(path: &str) -> String {
    format!("{}/", path.trim_end_matches('/'))
}

fn allowed(cell: &str, line: &str) -> Result<Vec<String>, TableError> {
    let names = quoted(cell);
    if names.is_empty() && cell != NOTHING {
        return Err(TableError(format!("a cell that is neither paths nor {NOTHING}: {line}")));
    }
    Ok(names)
}

fn quoted(cell: &str) -> Vec<String> {
    cell.split('`').skip(1).step_by(2).map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESIGN: &str = "# Design\n\n## Who may use what\n\nText.\n\n| Folder | May use, of ours | May use, from Rattle's repository |\n|---|---|---|\n| `spec/`, `spec/bsc/` | the other two of these | `rattle/logic/` |\n| `compiler/` | `spec/` | `antt/lib/` |\n| `compiler/proof/` | `compiler/` | nothing |\n| `tools/` | nothing | nothing |\n\nAfter.\n";

    fn table() -> Table {
        Table::parse(DESIGN).unwrap()
    }

    #[test]
    fn finds_the_longest_folder_that_holds_a_path() {
        assert_eq!(table().row_of("compiler/proof/Lib.antt").map(|(folder, _)| folder), Some("compiler/proof/"));
        assert_eq!(table().row_of("compiler/isa/src/lib.rt").map(|(folder, _)| folder), Some("compiler/"));
        assert!(table().row_of("kit/cli/main.rt").is_none());
    }

    #[test]
    fn lets_a_row_use_the_folders_it_names_and_no_others() {
        let table = table();
        let (own, compiler) = table.row_of("compiler/").unwrap();
        assert!(compiler.may_use_ours(own, "spec/"));
        assert!(compiler.may_use_ours(own, "compiler/"));
        assert!(!compiler.may_use_ours(own, "compiler/proof/"));
        assert!(compiler.may_use_rattle("antt/lib/native"));
        assert!(!compiler.may_use_rattle("antt/port/seplogic"));
    }

    #[test]
    fn reads_the_other_folders_of_the_same_row() {
        let table = table();
        let (own, spec) = table.row_of("spec/bsc/src/Lib.antt").unwrap();
        assert!(spec.may_use_ours(own, "spec/"));
    }

    #[test]
    fn refuses_a_page_without_the_table() {
        assert!(Table::parse("# Design\n").is_err());
    }
}
