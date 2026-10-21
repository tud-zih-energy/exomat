use std::path::{Path, PathBuf};

use exomat::experiment::table::{TableFragment, NA_STRING};
use exomat::experiment::ExperimentSeries;
use exomat::helper::archivist::find_marker_pwd;
use exomat::helper::errors::{Error, Result};
use exomat::helper::fs_names::MARKER_SERIES;
use log::info;

fn get_default_output(series_dir: &Path) -> Result<PathBuf> {
    let series_basename = series_dir
        .file_name()
        .ok_or(Error::Empty(format!(
            "no basename in series dir, wtf: {}",
            series_dir.display()
        )))?
        .to_str()
        .expect("filename can not be mapped to UTF8, wtf?");

    let series_fname = format!("{series_basename}.csv");

    Ok(series_dir.join(series_fname))
}

pub fn main(output: Option<PathBuf>) -> Result<()> {
    let series_dir = find_marker_pwd(MARKER_SERIES)?;
    let series = ExperimentSeries::parse(&series_dir)?;
    let fragment = TableFragment::try_from(&series)?;
    let rows = fragment.bake_rectangular(NA_STRING);

    let output = match output {
        Some(output) => output,
        None => get_default_output(series.location())?,
    };

    let mut writer = csv::Writer::from_path(&output).map_err(|err| Error::CsvError {
        reason: format!("could not create {}: {err}", output.display()),
    })?;
    for row in rows {
        writer.write_record(&row).map_err(|err| Error::CsvError {
            reason: format!("could not write {}: {err}", output.display()),
        })?;
    }
    writer.flush()?;

    info!("table written to {}", output.canonicalize()?.display());

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::test_fixtures::filled_series_run_na;
    use tempfile::NamedTempFile;

    #[test]
    fn make_table_with_explicit_output() {
        let series = filled_series_run_na();
        let run = series.path().join("runs").join("run_x_rep0");
        // table generation for empty files not supported
        std::fs::remove_file(run.join("out_empty")).unwrap();
        std::fs::write(run.join("environment.env"), "FOO=bar").unwrap();
        std::fs::write(run.join("out_value"), "42").unwrap();
        let output = NamedTempFile::new().unwrap();
        std::env::set_current_dir(series.path()).unwrap();

        main(Some(output.path().to_path_buf())).unwrap();

        let actual = std::fs::read_to_string(output.path()).unwrap();
        assert_eq!(actual, "FOO,value\nbar,42\n");
    }
}
