//! harness summary subcommand

use crate::bin::cli_structure::SourceCommand;
use exomat::experiment::ExperimentSource;
use exomat::helper::errors::{Error, Result};

use chrono::Local;
use log::{debug, trace};
use std::time::Duration;

pub fn main(subcommand: SourceCommand) -> Result<()> {
    trace!("Parsing experiment Source...");
    let source = ExperimentSource::parse(&std::env::current_dir()?)?;
    println!("{source}");

    match subcommand {
        SourceCommand::Summary {
            estimated_per_run,
            estimated_repetitions,
        } => source_summary(&source, estimated_per_run, estimated_repetitions),
    }
}

/// Summarizes the Experiment Source at `source`.
///
/// ## Parameters
/// - `estimate_s` & `estimate_rep`:
///     - `None` -> No estimated runtime is printed
/// - `estimate_s`:
///     - `Some(None)` -> Estimate is printed, based on a few possible durations per run
///     - `Some(x)` -> Estimate is printed based on x seconds per run
/// - `estimate_rep`:
///     - `Some(None)` -> Estimate is printed, based on one repetition per run
///     - `Some(y)` -> Estimate is printed based on y repetitions per run
///
/// ## Errors and Panics
/// - returns an `ioError` if `std::env::current_dir` is inaccessable
/// - returns an `EnvError` if $PWD cannot be parsed by ExperimentSource
/// - returns a `SummaryError` if the estimated runtime could not be calculated
/// - panics if the name of the Experiment could not be read from `source`
pub fn source_summary(
    source: &ExperimentSource,
    estimate_s: Option<Option<u64>>,
    estimate_rep: Option<Option<u64>>,
) -> Result<()> {
    // print summary, no matter the other options
    let exp_name = source.name().unwrap();

    // calculate estimation if one estimated value is given
    if estimate_rep.is_some() || estimate_s.is_some() {
        // default values
        let env_count = source.envs()?.len() as u64;
        let mut per_run = vec![1, 10, 60];
        let mut rep = 1;

        // reset values if the user gave custom values
        if let Some(Some(custom_estimate)) = estimate_s {
            per_run = vec![custom_estimate];
        };

        if let Some(Some(custom_estimate)) = estimate_rep {
            rep = custom_estimate;
        };

        println!("[{exp_name}] estimated runtime");
        for duration in per_run {
            debug!("calculating estimation for {env_count} environment(s), {duration}s per run and {rep} repetitions");
            let estimation =
                chrono::Duration::from_std(Duration::from_secs(env_count * duration * rep))
                    .map_err(|e| Error::SummaryError {
                        experiment: exp_name.clone(),
                        err: e.to_string(),
                    })?;

            debug!("calculating ETA");
            let eta = Local::now() + estimation;

            // print estimation
            println!(
                "{}s/run: {:02}:{:02}:{:02} (done {})",
                duration,
                estimation.num_hours(),
                estimation.num_minutes() % 60,
                estimation.num_seconds() % 60,
                eta.format("%H:%M")
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::{fixture, rstest};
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
    fn summary_no_source(src_skeleton: TempDir) {
        std::env::set_current_dir(&src_skeleton.path()).unwrap();
        let source = ExperimentSource::parse(src_skeleton.path()).unwrap();

        assert!(source_summary(&source, None, None).is_err())
    }

    #[rstest]
    fn summary_e2e(
        src_skeleton: TempDir,
        #[values(None, Some(None), Some(Some(0)), Some(Some(42)))] sec: Option<Option<u64>>,
        #[values(None, Some(None), Some(Some(0)), Some(Some(42)))] rep: Option<Option<u64>>,
    ) {
        std::env::set_current_dir(&src_skeleton.path()).unwrap();
        let source = ExperimentSource::parse(src_skeleton.path()).unwrap();

        assert!(source_summary(&source, sec, rep).is_ok());
    }
}
