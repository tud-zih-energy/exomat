use super::util::maybe_attach_logging_to_dir;
use crate::Result;
use exomat::experiment::experiment_run::RunStatus;
use exomat::experiment::table::{TableFragment, NA_STRING};
use exomat::experiment::{ExperimentRun, ExperimentSeries, ExperimentSource};
use exomat::harness::env::Environment;
use exomat::helper::errors::Error;
use exomat::helper::fs_names::file_name_string;

use chrono::Local;
use std::path::{Path, PathBuf};
use tracing::{debug, error, info};

pub fn main(
    experiment: PathBuf,
    trial: bool,
    output: Option<PathBuf>,
    repetitions: u32,
    no_copy_source: bool,
    failfast: bool,
) -> Result<()> {
    debug!("loading experiment source");
    let source = ExperimentSource::parse(&experiment)?;

    match trial {
        true => main_trial(source),
        false => main_series_all(source, output, repetitions, no_copy_source, failfast),
    }
}

fn main_series_all(
    experiment_source: ExperimentSource,
    output: Option<PathBuf>,
    repetitions: u32,
    no_copy_source: bool,
    failfast: bool,
) -> Result<()> {
    let output = match output {
        Some(output) => output,
        None => generate_series_filepath(experiment_source.location())?,
    };
    debug!("generating series");
    let series =
        ExperimentSeries::create(&experiment_source, output, repetitions, !no_copy_source)?;
    let series_full_location = series.location().canonicalize()?;

    maybe_attach_logging_to_dir(series.location());

    debug!("executing series");
    series.execute(failfast, false)?;

    debug!("execution done, checking status");
    let status = series.series_status()?;
    info!(
        "finished executing series at {} with overall status {status}",
        series_full_location.display()
    );

    match status.all_success() {
        true => Ok(()),
        false => Err(Error::HarnessRunError {
            experiment: series.series_name().to_string(),
            err: format!("could not execute all runs of series: {status}"),
        }),
    }
}

fn main_trial(experiment_source: ExperimentSource) -> Result<()> {
    use rand::seq::IteratorRandom;

    use rand::distr::Alphanumeric;
    use rand::RngExt;
    let random_string: String = rand::rng()
        .sample_iter(&Alphanumeric)
        .take(6)
        .map(char::from)
        .collect();

    let dirname = format!(
        "exomat-trial-{time}-{random_string}",
        time = Local::now().format("%Y-%m-%d-%H-%M-%S")
    );
    let output = std::env::temp_dir().join(dirname);

    let env: Environment = experiment_source
        .envs()?
        .into_values()
        .choose(&mut rand::rng())
        .ok_or_else(|| Error::HarnessRunError {
            experiment: experiment_source.location().display().to_string(),
            err: "cannot run a trial without any environments".to_string(),
        })?;

    debug!("generating trial run at {}", output.display());
    let trial_run = ExperimentRun::create(&experiment_source, &env, output)?;

    maybe_attach_logging_to_dir(trial_run.location());

    info!("executing trial run at {}", trial_run.location().display());
    trial_run.execute()?;

    debug!("checking status");
    let status = trial_run.status()?;
    // note: error is logged below anyways, hence no need to explictly log here
    info!("finished, status is: {status}");

    // print output summary
    match TableFragment::try_from(&trial_run) {
        Err(error) => error!("failed to collect table of outputs: {error}"),
        Ok(run_table) => {
            let table_vec = run_table.bake_rectangular(NA_STRING);

            let table_builder = tabled::builder::Builder::from_iter(table_vec);
            let mut table = table_builder.build();
            table
                // note: in combinations, this is transposing
                .with(tabled::settings::Rotate::Left)
                .with(tabled::settings::Reverse::rows(0))
                .with(tabled::settings::Panel::header(
                    "Values of env vars and out_ files",
                ))
                .with(tabled::settings::Style::sharp());
            println!("{table}");
        }
    }

    match status {
        RunStatus::Success => Ok(()),
        status => Err(Error::HarnessRunError {
            experiment: trial_run.run_name().to_string(),
            err: format!(
                "trial run at {} failed: {status}",
                trial_run.location().display()
            ),
        }),
    }
}

/// Build the filepath to a new series directory.
///
/// The name will be derived from the experiment name and the current date and time.
///
/// ## Errors
/// - returns an `IoError` if the current directory is inaccessable
pub fn generate_series_filepath(exp_source: &Path) -> Result<PathBuf> {
    let format = format!("{}-%Y-%m-%d-%H-%M-%S", file_name_string(exp_source));
    let dirname = PathBuf::from(Local::now().format(&format).to_string());
    Ok(std::env::current_dir()?
        .canonicalize()?
        .join(&dirname)
        .to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bin::cli_structure::Cli;
    use clap::Parser;
    use exomat::experiment::{ExperimentSeries, ExperimentSource};
    use rstest::{fixture, rstest};
    use std::collections::HashSet;
    use tempfile::TempDir;

    #[fixture]
    fn src_skeleton() -> TempDir {
        let temp_dir = TempDir::new().unwrap();
        let source = ExperimentSource::create_skeleton(temp_dir.path().join("source")).unwrap();

        std::fs::write(source.envs_dir().join("0.env"), "FOO=bar\n").unwrap();
        std::fs::write(source.envs_dir().join("1.env"), "FOO=baz\n").unwrap();

        temp_dir
    }

    #[rstest]
    fn test_trial(src_skeleton: TempDir) {
        let existing_dirs: HashSet<PathBuf> = std::fs::read_dir(std::env::temp_dir())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();

        main(
            src_skeleton.path().join("source"),
            true,
            None,
            1,
            false,
            true,
        )
        .unwrap();

        let output_dir = std::fs::read_dir(std::env::temp_dir())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .find(|path| {
                path.is_dir()
                    && !existing_dirs.contains(path) // ensure path is new
                    && path
                        .file_name()
                        .unwrap()
                        .to_string_lossy()
                        .starts_with("exomat-trial-")
            })
            .expect("trial run did not create an output directory");

        assert!(output_dir.is_dir());

        let trial_run = ExperimentRun::parse(&output_dir).unwrap();
        assert_eq!(trial_run.status().unwrap(), RunStatus::Success);

        std::fs::remove_dir_all(output_dir).unwrap();
    }

    #[rstest]
    fn naive_repetition(src_skeleton: TempDir, #[values(1, 3, 17)] repetitions: u32) {
        let output = src_skeleton.path().join("output");
        main(
            src_skeleton.path().join("source"),
            false,
            Some(output.clone()),
            repetitions,
            false,
            true,
        )
        .unwrap();

        let series = ExperimentSeries::parse(&output).unwrap();
        assert_eq!(series.runs().unwrap().len(), 2 * repetitions as usize);
    }

    #[rstest]
    fn failfast_behavior(src_skeleton: TempDir, #[values(true, false)] failfast: bool) {
        let source = ExperimentSource::parse(&src_skeleton.path().join("source")).unwrap();
        std::fs::write(
            source.template().join("run.sh"),
            "#!/usr/bin/env bash\nset -euo pipefail\nfalse\n",
        )
        .unwrap();

        let output = src_skeleton.path().join("output");
        // no matter if failfast enabled: there was an error, so overall result code must be error
        assert!(main(
            source.location().clone(),
            false,
            Some(output.clone()),
            1,
            false,
            failfast,
        )
        .is_err());

        let status = ExperimentSeries::parse(&output)
            .unwrap()
            .series_status()
            .unwrap();
        assert_eq!(status.failed, if failfast { 1 } else { 2 });
        assert_eq!(status.not_started, if failfast { 1 } else { 0 });
    }

    #[rstest]
    fn no_copy_source(src_skeleton: TempDir, #[values(true, false)] do_copy_source: bool) {
        let output = src_skeleton.path().join("output");
        main(
            src_skeleton.path().join("source"),
            false,
            Some(output.clone()),
            1,
            !do_copy_source,
            true,
        )
        .unwrap();

        assert_eq!(
            do_copy_source,
            output
                .join(exomat::helper::fs_names::SERIES_SRC_DIR)
                .exists()
        );
        assert!(ExperimentSeries::parse(&output)
            .unwrap()
            .series_status()
            .unwrap()
            .all_success());
    }

    #[rstest]
    fn trial_args_incompatible(src_skeleton: TempDir) {
        let source = src_skeleton.path().join("source");
        let source = source.to_str().unwrap();

        assert!(
            Cli::try_parse_from(["argv0", "run", source, "--trial", "--repetitions", "2",])
                .is_err()
        );
        assert!(
            Cli::try_parse_from(["argv0", "run", source, "--trial", "--output", "FOO",]).is_err()
        );

        assert!(Cli::try_parse_from(["argv0", "run", source, "--ff", "--no-ff"]).is_err());
        assert!(Cli::try_parse_from(["argv0", "run", source, "--ff"]).is_ok());
        assert!(Cli::try_parse_from(["argv0", "run", source, "--no-ff"]).is_ok());
    }
}
