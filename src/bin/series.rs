use super::util::maybe_attach_logging_to_dir;
use crate::bin::cli_structure::SeriesCommand;
use exomat::experiment::experiment_run::RunStatus;
use exomat::experiment::ExperimentSeries;
use exomat::helper::{
    archivist::find_marker_pwd,
    errors::{Error, Result},
    fs_names::MARKER_SERIES,
};

use tracing::{debug, info, trace, warn};

pub fn main(subcommand: SeriesCommand) -> Result<()> {
    let series_dir = find_marker_pwd(MARKER_SERIES)?;
    let series = ExperimentSeries::parse(&series_dir)?;

    match subcommand {
        SeriesCommand::Resume { ff, no_ff } => main_resume(series, ff || !no_ff),
        SeriesCommand::ResetStatus => main_reset_status(series),
        SeriesCommand::Status => {
            println!("{}", series.series_status()?);
            Ok(())
        }
    }
}

fn main_resume(series: ExperimentSeries, failfast: bool) -> Result<()> {
    maybe_attach_logging_to_dir(series.location());

    let status_prev = series.series_status()?;
    debug!(
        "resuming series {} from status {status_prev}",
        series.series_name(),
    );

    if 0 == status_prev.not_started {
        warn!("no runs not started yet, nothing will happen");
    }

    let status = series.execute(failfast, true)?;

    info!("series status: {status}");

    match status.all_success() {
        true => Ok(()),
        false => Err(Error::HarnessRunError {
            experiment: series.series_name().to_string(),
            err: format!("could not execute all runs of series: {status}"),
        }),
    }
}

fn main_reset_status(series: ExperimentSeries) -> Result<()> {
    let runs = series.runs()?;

    if runs.is_empty() {
        warn!("series has no runs, wtf?");
        return Ok(());
    }

    let mut reset_runs_cnt = 0usize;
    for run in runs {
        trace!("handling run {}", run.run_name());
        let run_status = run.status()?;
        if RunStatus::StartedButNotFinished == run_status {
            warn!("status of run {} is started but not finished -- aborted abnormally. perhaps investigate?", run.run_name());
        }

        match run_status {
            RunStatus::Success | RunStatus::NotStarted => {
                trace!("status is {run_status}, not touching")
            }
            RunStatus::ExitNonZero(_) | RunStatus::StartedButNotFinished => {
                run.reset_status()?;
                reset_runs_cnt += 1;
            }
        }
    }

    info!("reset status of {reset_runs_cnt} runs");

    match reset_runs_cnt  {
        0 => warn!("no status of any run reset, are there even started, but non-successful runs in series?"),
        _ => warn!("reminder: resetting run status is by force -- old data remains -- ensure your run.sh can handle it"),
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    use exomat::experiment::ExperimentSource;
    use exomat::experiment::SeriesStatus;
    use exomat::helper::fs_names::{
        EXOMAT_LOG, RUN_OUT_EXOMAT_RUN_EXIT_CODE, RUN_OUT_EXOMAT_START_TIMESTAMP,
    };

    #[rstest]
    fn resume_executes_not_started_runs() {
        let workspace = tempfile::tempdir().unwrap();
        let source = ExperimentSource::create_skeleton(workspace.path().join("source")).unwrap();
        let series =
            ExperimentSeries::create(&source, workspace.path().join("series"), 2, true).unwrap();
        let runs = series.runs().unwrap();

        runs[0].execute().unwrap();
        assert_eq!(1, series.series_status().unwrap().success);
        assert_eq!(1, series.series_status().unwrap().not_started);

        main_resume(series.clone(), true).unwrap();

        assert!(series.series_status().unwrap().all_success());
        assert!(series.location().join(EXOMAT_LOG).is_file());
    }

    #[rstest]
    fn reset_status_resets_failed_run() {
        let workspace = tempfile::tempdir().unwrap();
        let source = ExperimentSource::create_skeleton(workspace.path().join("source")).unwrap();
        let series =
            ExperimentSeries::create(&source, workspace.path().join("series"), 4, true).unwrap();
        let runs = series.runs().unwrap();

        std::fs::write(runs[0].location().join(RUN_OUT_EXOMAT_START_TIMESTAMP), "0").unwrap();
        std::fs::write(runs[0].location().join(RUN_OUT_EXOMAT_RUN_EXIT_CODE), "1").unwrap();
        assert_eq!(RunStatus::ExitNonZero(1), runs[0].status().unwrap());

        std::fs::write(runs[1].location().join(RUN_OUT_EXOMAT_START_TIMESTAMP), "0").unwrap();
        std::fs::write(runs[1].location().join(RUN_OUT_EXOMAT_RUN_EXIT_CODE), "0").unwrap();
        assert_eq!(RunStatus::Success, runs[1].status().unwrap());

        assert_eq!(
            series.series_status().unwrap(),
            SeriesStatus {
                not_started: 2,
                not_finished: 0,
                failed: 1,
                success: 1
            }
        );

        main_reset_status(series.clone()).unwrap();

        assert_eq!(
            series.series_status().unwrap(),
            SeriesStatus {
                not_started: 3,
                not_finished: 0,
                failed: 0,
                success: 1
            }
        );
    }
}
