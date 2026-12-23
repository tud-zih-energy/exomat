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
/// ## Errors and Panics
/// - returns an `ioError` if `std::env::current_dir` is inaccessable
/// - returns an `EnvError` if $PWD cannot be parsed by ExperimentSource
/// - returns a `SummaryError` if the estimated runtime could not be calculated
/// - panics if the name of the Experiment could not be read from `source`
pub fn source_summary(
    source: &ExperimentSource,
    estimate_s: Vec<u64>,
    estimate_rep: u64,
) -> Result<()> {
    // print summary, no matter the other options
    let exp_name = source.name().unwrap();
    let env_count = source.envs()?.len() as u64;

    println!("[{exp_name}] estimated runtime");
    for duration in estimate_s {
        debug!("calculating estimation for {env_count} environment(s), {duration}s per run and {estimate_rep} repetitions");
        let estimation =
            chrono::Duration::from_std(Duration::from_secs(env_count * duration * estimate_rep))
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
    fn summary_e2e(
        src_skeleton: TempDir,
        #[values(0, 1, 23)] rep: u64,
        #[values(vec![], vec![0], vec![0,0], vec![4, 0, 72])] sec: Vec<u64>,
    ) {
        std::env::set_current_dir(&src_skeleton.path()).unwrap();
        let source = ExperimentSource::parse(src_skeleton.path()).unwrap();

        assert!(source_summary(&source, sec, rep).is_ok());
    }
}
