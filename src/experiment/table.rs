//! Generate Tables from experiment series & runs

use std::collections::{BTreeSet, HashMap};
use tracing::{error, warn};

use super::experiment_run::ExperimentRun;
use super::experiment_series::ExperimentSeries;
use super::out_files::OutFiles;
use crate::harness::env::Environment;
use crate::helper::errors::{Error, Result};

pub const NA_STRING: &str = "NA";

/// Some Columns & Rows, can be combined
#[derive(Debug, Clone)]
pub struct TableFragment {
    /// A list of rows, each row contains one value per column
    ///
    /// Note: This data structure is intended to be sparse
    pub rows_cell_by_column: Vec<HashMap<String, String>>,
}

impl TableFragment {
    /// populate self from out_ files
    ///
    /// Duplicate single-line out files such that their content is repeated for every row.
    ///
    /// Logs an `Error` if there is an empty `out_` file.
    pub fn from_outfiles(out_files: &OutFiles) -> Self {
        let row_count = out_files
            .lines_by_var_name
            .values()
            .map(Vec::len)
            .max()
            .unwrap_or(0);

        for (var_name, lines) in &out_files.lines_by_var_name {
            if lines.is_empty() {
                error!("out file for variable {var_name:?} is empty, dropping for table");
            }
        }

        let mut rows_cell_by_column = Vec::with_capacity(row_count);
        for row_index in 0..row_count {
            let mut row = HashMap::new();

            for (var_name, lines) in &out_files.lines_by_var_name {
                if lines.is_empty() {
                    continue;
                }

                // note: should (tm) only fail on exceeding index or missing var name, both are
                // checked before reaching here
                let value = out_files
                    .get_value(var_name, row_index)
                    .expect("failed to read from OutFiles, wtf?");
                row.insert(var_name.clone(), value.clone());
            }

            rows_cell_by_column.push(row);
        }

        Self {
            rows_cell_by_column,
        }
    }

    /// Insert environment variables into every row
    ///
    /// Logs an `error` if the env variable shadows an existing column.
    /// Logs a `warn` if there are no rows.
    pub fn insert_env(&mut self, env: &Environment) {
        if self.rows_cell_by_column.is_empty() {
            warn!("cannot insert environment variables into a table without rows");
            return;
        }

        for row in &mut self.rows_cell_by_column {
            for (var_name, value) in env {
                if row.insert(var_name.clone(), value.clone()).is_some() {
                    error!("environment variable {var_name:?} shadows an existing column");
                }
            }
        }
    }

    /// restructure all rows into csv-like shape
    ///
    /// Return value contains a header row.
    /// Replace missing values by na_string.
    pub fn bake_rectangular(&self, na_string: &str) -> Vec<Vec<String>> {
        let mut column_names = BTreeSet::new();
        for row in &self.rows_cell_by_column {
            column_names.extend(row.keys().cloned());
        }

        let mut rectangular = vec![column_names.iter().cloned().collect()];
        for row in &self.rows_cell_by_column {
            let mut rectangular_row = Vec::with_capacity(column_names.len());
            for column_name in &column_names {
                rectangular_row.push(
                    row.get(column_name)
                        .cloned()
                        .unwrap_or_else(|| na_string.to_string()),
                );
            }
            rectangular.push(rectangular_row);
        }

        rectangular
    }
}

impl std::ops::Add for TableFragment {
    type Output = Self;

    fn add(mut self, mut other: Self) -> Self {
        self.rows_cell_by_column
            .append(&mut other.rows_cell_by_column);
        self
    }
}

impl std::convert::TryFrom<&ExperimentRun> for TableFragment {
    type Error = Error;

    /// Loads env & out files from experiment run
    fn try_from(run: &ExperimentRun) -> Result<Self> {
        let mut fragment = Self::from_outfiles(&run.out_files()?);
        fragment.insert_env(&run.env()?);
        Ok(fragment)
    }
}

impl std::convert::TryFrom<&ExperimentSeries> for TableFragment {
    type Error = Error;

    /// Loads env & out files from all experiment runs from an experiment series
    fn try_from(series: &ExperimentSeries) -> Result<Self> {
        let mut fragment = Self {
            rows_cell_by_column: Vec::new(),
        };

        for run in series.runs()? {
            fragment = fragment + Self::try_from(&run)?;
        }

        Ok(fragment)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use rstest::rstest;
    use tempfile::TempDir;

    use crate::experiment::ExperimentSource;
    use crate::test_fixtures::setup_run_dir;

    fn out_files(entries: &[(&str, &[&str])]) -> OutFiles {
        OutFiles {
            lines_by_var_name: entries
                .iter()
                .map(|(name, lines)| {
                    (
                        name.to_string(),
                        lines.iter().map(|line| line.to_string()).collect(),
                    )
                })
                .collect(),
        }
    }

    fn row(entries: &[(&str, &str)]) -> HashMap<String, String> {
        entries
            .iter()
            .map(|(column, value)| (column.to_string(), value.to_string()))
            .collect()
    }

    fn cells(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    fn environment(entries: &[(&str, &str)]) -> Environment {
        entries
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect()
    }

    #[rstest]
    fn from_outfiles_creates_rows_and_repeats_single_line_values() {
        let out_files = out_files(&[
            ("single", &["only"]),
            ("multiple", &["first", "second", "third"]),
            ("other_multiple", &["a", "b", "c"]),
        ]);

        let fragment = TableFragment::from_outfiles(&out_files);

        assert_eq!(
            fragment.rows_cell_by_column,
            vec![
                row(&[
                    ("single", "only"),
                    ("multiple", "first"),
                    ("other_multiple", "a"),
                ]),
                row(&[
                    ("single", "only"),
                    ("multiple", "second"),
                    ("other_multiple", "b"),
                ]),
                row(&[
                    ("single", "only"),
                    ("multiple", "third"),
                    ("other_multiple", "c"),
                ]),
            ]
        );
    }

    #[rstest]
    fn from_outfiles_with_only_single_line_files_creates_one_row() {
        let out_files = out_files(&[("a", &["first"]), ("b", &["second"])]);

        let fragment = TableFragment::from_outfiles(&out_files);

        assert_eq!(
            fragment.rows_cell_by_column,
            vec![row(&[("a", "first"), ("b", "second")])]
        );
    }

    #[rstest]
    fn from_outfiles_without_files_creates_no_rows() {
        let fragment = TableFragment::from_outfiles(&out_files(&[]));

        assert!(fragment.rows_cell_by_column.is_empty());
    }

    #[rstest]
    fn from_outfiles_skips_empty_files() {
        let out_files = out_files(&[("empty", &[]), ("multiple", &["first", "second"])]);

        let fragment = TableFragment::from_outfiles(&out_files);

        assert_eq!(
            fragment.rows_cell_by_column,
            vec![
                row(&[("multiple", "first")]),
                row(&[("multiple", "second")]),
            ]
        );
    }

    #[rstest]
    fn from_outfiles_with_only_empty_files_creates_no_rows() {
        let out_files = out_files(&[("empty", &[]), ("also_empty", &[])]);

        let fragment = TableFragment::from_outfiles(&out_files);

        assert!(fragment.rows_cell_by_column.is_empty());
    }

    #[rstest]
    fn insert_env_adds_all_variables_to_every_row() {
        let mut fragment = TableFragment {
            rows_cell_by_column: vec![row(&[("out_a", "a0")]), row(&[("out_b", "b1")])],
        };
        let env = environment(&[("FOO", "foo"), ("BAR", "bar")]);

        fragment.insert_env(&env);

        assert_eq!(
            fragment.rows_cell_by_column,
            vec![
                row(&[("out_a", "a0"), ("FOO", "foo"), ("BAR", "bar")]),
                row(&[("out_b", "b1"), ("FOO", "foo"), ("BAR", "bar")]),
            ]
        );
    }

    #[rstest]
    fn insert_env_with_empty_environment_leaves_rows_unchanged() {
        let original_rows = vec![row(&[("out_a", "a0")])];
        let mut fragment = TableFragment {
            rows_cell_by_column: original_rows.clone(),
        };

        fragment.insert_env(&Environment::new());

        assert_eq!(fragment.rows_cell_by_column, original_rows);
    }

    #[rstest]
    fn bake_rectangular_fills_only_missing_cells_with_the_na_string() {
        let fragment = TableFragment {
            rows_cell_by_column: vec![
                row(&[("a", "a0"), ("b", "b0")]),
                row(&[("b", ""), ("c", "c1")]),
                row(&[("a", "a2")]),
            ],
        };

        let rectangular = fragment.bake_rectangular("<missing>");

        assert_eq!(
            rectangular,
            vec![
                cells(&["a", "b", "c"]),
                cells(&["a0", "b0", "<missing>"]),
                cells(&["<missing>", "", "c1"]),
                cells(&["a2", "<missing>", "<missing>"]),
            ]
        );
    }

    #[rstest]
    fn bake_rectangular_empty_fragment_returns_only_an_empty_header() {
        let fragment = TableFragment {
            rows_cell_by_column: Vec::new(),
        };

        assert_eq!(
            fragment.bake_rectangular(NA_STRING),
            vec![Vec::<String>::new()]
        );
    }

    #[rstest]
    fn try_from_experiment_run_loads_env_and_out_files(setup_run_dir: TempDir) {
        let run = ExperimentRun {
            dir: setup_run_dir.path().to_path_buf(),
        };

        let fragment = TableFragment::try_from(&run).unwrap();

        assert_eq!(
            fragment.rows_cell_by_column,
            vec![
                row(&[
                    ("VAR1", "foo"),
                    ("VAR2", "bar"),
                    ("number", "1"),
                    ("word", "one"),
                ]),
                row(&[
                    ("VAR1", "foo"),
                    ("VAR2", "bar"),
                    ("number", "2"),
                    ("word", "two"),
                ]),
            ]
        );
    }

    #[rstest]
    fn try_from_experiment_series_combines_all_runs() {
        use crate::harness::env::ENV_NAME_REPETITION;

        let tempdir = TempDir::new().unwrap();
        let source = ExperimentSource::create_skeleton(tempdir.path().join("source")).unwrap();
        environment(&[("FOO", "foo")])
            .to_file(&source.envs_dir().join("0.env"))
            .unwrap();
        let series =
            ExperimentSeries::create(&source, tempdir.path().join("series"), 2, true).unwrap();
        for run in series.runs().unwrap() {
            std::fs::write(run.location().join("out_value"), "output").unwrap();
        }

        let fragment = TableFragment::try_from(&series).unwrap();

        assert_eq!(fragment.rows_cell_by_column.len(), 2);
        assert!(fragment.rows_cell_by_column.contains(&row(&[
            ("FOO", "foo"),
            (ENV_NAME_REPETITION, "0"),
            ("value", "output"),
        ])));
        assert!(fragment.rows_cell_by_column.contains(&row(&[
            ("FOO", "foo"),
            (ENV_NAME_REPETITION, "1"),
            ("value", "output"),
        ])));
    }
}
