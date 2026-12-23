//! harness summary subcommand

use crate::bin::cli_structure::SourceCommand;
use exomat::experiment::ExperimentSource;
use exomat::helper::errors::Result;

use chrono::Local;
use humantime::format_duration;
use log::{debug, trace};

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

    println!("[{exp_name}] estimated runtime for {estimate_rep} run(s)");
    for seconds in estimate_s {
        debug!("calculating estimation for {env_count} environment(s), {seconds}s per run and {estimate_rep} repetitions");
        let estimation = std::time::Duration::from_secs(env_count * seconds * estimate_rep);

        debug!("calculating ETA");
        let eta = Local::now() + estimation;
        let duration = format_duration(estimation);

        // print estimation
        println!("{seconds}s/run: {duration} (done {})", eta.format("%H:%M"));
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
