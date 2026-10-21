//! Utitlities to handle `out_` files

use std::collections::HashMap;
use std::path::Path;

use crate::helper::errors::{Error, Result};

/// All out_ files from a single run (or directory)
pub struct OutFiles {
    /// file content by file name
    ///
    /// E.g. given `out_a` with the content "FOO\nBAR", this will contain `{"a": ["FOO", "BAR"]}`
    pub lines_by_var_name: HashMap<String, Vec<String>>,
}

impl OutFiles {
    /// Parse out files from a single directory
    ///
    /// File content is trimmed before parsing
    ///
    /// Line Balancing: A file must contain either one line, or multiple lines.
    /// All files that contain multiple lines must contain the same number of lines.
    ///
    /// Warns:
    /// - (After trimming) a `out_` file is empty
    ///
    /// Errors:
    /// - There is a file `out_` (i.e. there is no variable name)
    /// - The number of lines per `out_` file is not balanced (see above)
    pub fn parse(dir: &Path) -> Result<Self> {
        let mut lines_by_var_name = HashMap::new();
        let mut multiline_file_len = None;

        for entry in dir.read_dir()? {
            let entry = entry?;
            let path = entry.path();

            if !path.is_file() {
                continue;
            }

            let file_name = entry.file_name();
            let file_name = file_name.to_string_lossy();
            let Some(var_name) = file_name.strip_prefix("out_") else {
                continue;
            };

            if var_name.is_empty() {
                return Err(Error::Empty(
                    "variable name (prefix out_ alone is not permitted)".to_string(),
                ));
            }

            let content = std::fs::read_to_string(&path)?;
            let content = content.trim();
            let lines = if content.is_empty() {
                tracing::warn!("out file {} is empty after trimming", path.display());
                vec![String::new()]
            } else {
                content.split('\n').map(str::to_string).collect()
            };

            if lines.len() > 1 {
                if let Some(expected_len) = multiline_file_len {
                    if lines.len() != expected_len {
                        return Err(Error::ReaderError {
                            dir: dir.display().to_string(),
                            reason: format!(
                                "unbalanced out files: {} has {} lines, expected {expected_len}",
                                path.display(),
                                lines.len()
                            ),
                        });
                    }
                } else {
                    multiline_file_len = Some(lines.len());
                }
            }

            lines_by_var_name.insert(var_name.to_string(), lines);
        }

        Ok(Self { lines_by_var_name })
    }

    /// retrieve one line from an `out_` file
    ///
    /// Given `out_` file for `var_name` exists,
    /// - and the `out_` file has multiple lines: return the line index
    /// - and the `out_` file has a single line:
    ///     - if index is **less** than the maximum line number across all out files of: return first line
    ///     - otherwise error
    ///
    /// Effectively, this implements that the first line is repeated until it matches the longest
    /// `out_` file.
    ///
    /// Errors:
    /// - there is no `out_` file for `var_name`
    /// - `index` exceeds the number of lines
    pub fn get_value(&self, var_name: &str, index: usize) -> Result<&String> {
        let lines = self
            .lines_by_var_name
            .get(var_name)
            .ok_or_else(|| Error::Empty(format!("no out file exists for variable {var_name:?}")))?;
        let max_lines = self
            .lines_by_var_name
            .values()
            .map(Vec::len)
            .max()
            .unwrap_or(0);

        if index >= max_lines {
            return Err(Error::IndexOutOfRange {
                index,
                limit: max_lines,
            });
        }

        match lines.len() {
            0 => Err(Error::Empty(format!(
                "out file for variable {var_name:?} is empty"
            ))),
            1 => Ok(&lines[0]), // repeat single line
            _ => lines.get(index).ok_or(Error::IndexOutOfRange {
                index,
                limit: lines.len(),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use rstest::{fixture, rstest};
    use tempfile::TempDir;

    fn write_file(dir: &TempDir, name: &str, content: &str) {
        std::fs::write(dir.path().join(name), content).unwrap();
    }

    #[fixture]
    fn out_files() -> OutFiles {
        OutFiles {
            lines_by_var_name: HashMap::from([
                ("single".to_string(), vec!["only".to_string()]),
                (
                    "multiple".to_string(),
                    vec![
                        "first".to_string(),
                        "second".to_string(),
                        "third".to_string(),
                    ],
                ),
            ]),
        }
    }

    #[rstest]
    fn parse_reads_and_trims_out_files() {
        let dir = TempDir::new().unwrap();
        write_file(&dir, "out_single", "\n  only  \n");
        write_file(&dir, "out_multiple", "first\nsecond\n");
        write_file(&dir, "out_multiple_too", "1\n2");

        let parsed = OutFiles::parse(dir.path()).unwrap();

        assert_eq!(
            parsed.lines_by_var_name,
            HashMap::from([
                ("single".to_string(), vec!["only".to_string()]),
                (
                    "multiple".to_string(),
                    vec!["first".to_string(), "second".to_string()],
                ),
                (
                    "multiple_too".to_string(),
                    vec!["1".to_string(), "2".to_string()],
                ),
            ])
        );
    }

    #[rstest]
    fn parse_ignores_entries_that_are_not_out_files() {
        let dir = TempDir::new().unwrap();
        write_file(&dir, "unrelated", "ignored");
        std::fs::create_dir(dir.path().join("out_directory")).unwrap();

        let parsed = OutFiles::parse(dir.path()).unwrap();

        assert!(parsed.lines_by_var_name.is_empty());
    }

    #[rstest]
    fn parse_rejects_out_file_without_variable_name() {
        let dir = TempDir::new().unwrap();
        write_file(&dir, "out_", "value");

        assert!(OutFiles::parse(dir.path()).is_err());
    }

    #[rstest]
    fn parse_rejects_unbalanced_multiline_files() {
        let dir = TempDir::new().unwrap();
        write_file(&dir, "out_two", "first\nsecond");
        write_file(&dir, "out_three", "first\nsecond\nthird");

        assert!(OutFiles::parse(dir.path()).is_err());
    }

    #[rstest]
    fn parse_accepts_empty_out_file() {
        let dir = TempDir::new().unwrap();
        write_file(&dir, "out_empty", " \n ");

        let parsed = OutFiles::parse(dir.path()).unwrap();

        assert_eq!(
            &vec!["".to_string()],
            parsed.lines_by_var_name.get("empty").unwrap()
        );
    }

    #[rstest]
    #[case::first_line_of_multiline_file("multiple", 0, "first")]
    #[case::later_line_of_multiline_file("multiple", 2, "third")]
    #[case::single_line_file_at_index_zero("single", 0, "only")]
    #[case::single_line_file_repeats_value("single", 2, "only")]
    fn get_value_returns_expected_line(
        out_files: OutFiles,
        #[case] var_name: &str,
        #[case] index: usize,
        #[case] expected: &str,
    ) {
        assert_eq!(out_files.get_value(var_name, index).unwrap(), expected);
    }

    #[rstest]
    #[case::multiline_file("multiple")]
    #[case::single_line_file("single")]
    fn get_value_rejects_index_beyond_longest_file(out_files: OutFiles, #[case] var_name: &str) {
        assert!(out_files.get_value(var_name, 3).is_err());
    }

    #[rstest]
    fn get_value_rejects_unknown_variable(out_files: OutFiles) {
        assert!(out_files.get_value("missing", 0).is_err());
    }

    #[rstest]
    fn get_value_rejects_nonzero_index_when_all_files_have_one_line() {
        let files = OutFiles {
            lines_by_var_name: HashMap::from([("single".to_string(), vec!["only".to_string()])]),
        };

        assert!(files.get_value("single", 1).is_err());
    }
}
