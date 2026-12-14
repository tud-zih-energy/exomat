use super::SeriesStatus;
use crate::experiment::{experiment_run::RunStatus, ExperimentRun, ExperimentSource};
use crate::harness::env::ENV_NAME_REPETITION;
use crate::helper::{
    archivist::create_harness_file,
    errors::{Error, Result},
    fs_names::*,
};

use indicatif::ProgressStyle;
use rand::seq::SliceRandom;
use std::path::{Path, PathBuf};
use tracing::{debug, error, info, info_span, trace, warn};
use tracing_indicatif::span_ext::IndicatifSpanExt;

/// Container for an Experiment Series
#[derive(Debug, PartialEq, Clone)]
pub struct ExperimentSeries {
    pub dir: PathBuf,
}

impl ExperimentSeries {
    /// generate a new series on disk
    ///
    /// Generate `repetitions` runs for each env in `source`.
    /// Errors if `series_dst` already exists.
    ///
    /// Adds the repetition number to each run environment.
    ///
    /// Copies source if copy_source is set. (Recommended by default)
    pub fn create(
        source: &ExperimentSource,
        series_dst: PathBuf,
        repetitions: u32,
        copy_source: bool,
    ) -> Result<Self> {
        if 0 == repetitions {
            return Err(Error::HarnessCreateError {
                entry: series_dst.to_string_lossy().to_string(),
                reason: "repetitions must be >0".to_string(),
            });
        }

        trace!("creating new dir for series");
        std::fs::create_dir(&series_dst)?;

        trace!("initializing envs");
        let runs_dir = series_dst.join(SERIES_RUNS_DIR);
        std::fs::create_dir(&runs_dir)?;
        let source_envs = source.envs()?;

        let total_runs = source_envs.len() * repetitions as usize;
        let mut runs_order: Vec<usize> = (0..total_runs).collect();
        runs_order.shuffle(&mut rand::rng());

        let mut run_index = 0;

        for (env_path, mut env) in source_envs {
            let env_name = env_path
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or(uuid::Uuid::new_v4().to_string());

            for repetition in 0..repetitions {
                trace!(
                    "spawning env {env_name} repetition {}/{repetitions}",
                    repetition
                );

                let run_dir_name = format!(
                    "run{run_order:0total_runs_width$}_env_{env_name}_rep{repetition}",
                    run_order = runs_order[run_index],
                    total_runs_width = format!("{}", total_runs - 1).len()
                );
                let run_dir_path = runs_dir.join(run_dir_name);
                env.add_env(ENV_NAME_REPETITION.to_string(), repetition.to_string());
                ExperimentRun::create(source, &env, run_dir_path)?;

                run_index += 1;
            }
        }

        if copy_source {
            trace!("copying source");
            let series_cp = series_dst.join(SERIES_SRC_DIR);
            std::fs::create_dir(&series_cp)?;
            crate::helper::cp_recursive_content(source.location(), &series_cp)?;

            trace!("adjusting markers for source copy");
            std::fs::remove_file(series_cp.join(MARKER_SRC))?;
            let _ = create_harness_file(&series_cp.join(MARKER_SRC_CP))?;
        } else {
            debug!("skipping source copy");
        }

        debug!(
            "created series in {}, adding marker file",
            series_dst.display()
        );
        let _ = create_harness_file(&series_dst.join(MARKER_SERIES))?;

        Ok(Self { dir: series_dst })
    }

    /// Summarize status of all runs of series
    pub fn series_status(&self) -> Result<SeriesStatus> {
        SeriesStatus::try_from(
            self.runs()?
                .iter()
                .map(|run| run.status())
                .collect::<Vec<_>>(),
        )
    }

    /// Returns the Experiment name, uses series dir name
    ///
    /// For errors, see `ExperimentSource::name()`
    pub fn series_name(&self) -> &str {
        self.location()
            .file_name()
            .expect("basename of dir must be available")
            .to_str()
            .expect("basename contains non-utf8 characters, wtf?!")
    }

    /// Returns the location in the filesystem of this Experiment Series.
    pub fn location(&self) -> &PathBuf {
        &self.dir
    }

    /// Returns the list of Experiment Runs.
    pub fn runs(&self) -> Result<Vec<ExperimentRun>> {
        let runs_dir = self.dir.join(SERIES_RUNS_DIR);
        let mut runs = Vec::new();
        for entry in std::fs::read_dir(runs_dir)? {
            let entry = entry?;
            let path = entry.path();
            if !path.is_dir() {
                warn!("there is a non-dir in the runs directory; skipping");
                continue;
            }

            runs.push(ExperimentRun::parse(&path)?);
        }

        runs.sort_by_cached_key(|run| run.run_name().to_string());

        Ok(runs)
    }

    /// execute all runs
    ///
    /// - `failfast`:
    ///   if set to true, abort on first failed run execution.
    ///   if set to false keep executing after failure
    /// - `resume`: resume existing series.
    ///   if set to true, try to run all runs with status not started, ignore finished runs
    ///   if set to false, abort if there is a single run that is already started.
    ///
    /// Errors if there is an error in infrastructure -- `exit 1` is not an Error (!!)
    ///
    /// Returns series status.
    /// Return Ok() even if a run exits non-zero (!!)
    pub fn execute(&self, failfast: bool, resume: bool) -> Result<SeriesStatus> {
        let series_status = self.series_status()?;
        if !resume {
            debug!("ensure disabled, ensuring all runs are not started yet");
            if series_status.total() != series_status.not_started {
                return Err(Error::HarnessRunError {
                    experiment: self.series_name().to_string(),
                    err: format!("tried to execute series but some runs already started -- use resume?; {series_status}"),
                });
            }
        }

        let runs = self.runs()?;

        let series_span = info_span!("run_series");
        series_span.pb_set_style(
            &ProgressStyle::with_template("[{elapsed_precise}] [{bar:.green}] {pos}/{len} ({eta})")
                .unwrap()
                .progress_chars("=>-"),
        );
        series_span.pb_set_length(series_status.not_started as u64);
        series_span.pb_set_message("run experiment series");
        series_span.pb_set_finish_message("all experiments done");
        let _span_entered = series_span.enter();
        tracing::Span::current().pb_tick(); // show on 0th repetition

        info!("Starting experiment runs for {}", self.series_name());
        info!(
            "{} runs already executed, {} remaining to run",
            series_status.total() - series_status.not_started,
            series_status.not_started
        );
        for run in runs {
            let run_status = run.status()?;

            if RunStatus::NotStarted != run_status {
                debug!("run previously started, skipping now: {}", run.run_name());
                continue;
            }

            debug!("executing run: {}", run.run_name());
            let run_status = run.execute()?;
            tracing::Span::current().pb_inc(1);

            if run_status != RunStatus::Success {
                error!(
                    "run {} did not finish successfully, but with: {run_status}; perhaps review log?",
                    run.run_name(),
                );
                if failfast {
                    debug!("failfast is set, arborting series");
                    return self.series_status();
                }
            }
        }

        self.series_status()
    }

    /// Parses an Experiment Series directory into an ExperimentSeries object.
    pub fn parse(exp_series_dir: &Path) -> Result<Self> {
        let dir = exp_series_dir.to_path_buf();
        if !dir.join(MARKER_SERIES).is_file() {
            return Err(Error::LoadingError(format!(
                "series marker file missing in {}",
                dir.display()
            )));
        }

        Ok(Self { dir })
    }
}

// ========================== Tests ==========================

#[cfg(test)]
mod tests {
    use super::*;

    use crate::harness::env::Environment;
    use crate::test_fixtures::{env_a1, env_foo};
    use rstest::{fixture, rstest};
    use tempfile::TempDir;
    use tracing_test::traced_test;

    struct SeriesWithHandles {
        // handles to keep dir w/ run alive
        tempdir: TempDir,
        // run.sh succeeds
        source: ExperimentSource,
        // run.sh fails
        #[allow(dead_code)]
        source_fails: ExperimentSource,
        series: ExperimentSeries,
        series_fails: ExperimentSeries,
    }

    #[fixture]
    fn series_with_handles(env_a1: Environment, env_foo: Environment) -> SeriesWithHandles {
        let populate_src = |dir: PathBuf, new_run_sh: Option<&str>| -> ExperimentSource {
            let source = ExperimentSource::create_skeleton(dir).unwrap();
            env_a1.to_file(&source.envs_dir().join("0.env")).unwrap();
            env_foo.to_file(&source.envs_dir().join("1.env")).unwrap();

            if let Some(new_run_sh) = new_run_sh {
                std::fs::write(source.template().join(SRC_RUN_FILE), new_run_sh).unwrap()
            }

            source
        };

        let tempdir = tempfile::TempDir::new().unwrap();
        let src_dst = tempdir.path().join("source_dir");
        let source = populate_src(src_dst, None);

        let src_fails_dst = tempdir.path().join("source_fails_dir");
        let source_fails = populate_src(
            src_fails_dst,
            Some(
                "#!/usr/bin/env bash
set -euo pipefail

false",
            ),
        );

        let series_dst = tempdir.path().join("series");
        let series = ExperimentSeries::create(&source, series_dst, 1, true).unwrap();

        let series_fails_dst = tempdir.path().join("series_fails");
        let series_fails =
            ExperimentSeries::create(&source_fails, series_fails_dst, 5, true).unwrap();

        SeriesWithHandles {
            tempdir,
            source,
            source_fails,
            series,
            series_fails,
        }
    }

    #[rstest]
    #[traced_test]
    fn create_simple(
        series_with_handles: SeriesWithHandles,
        env_a1: Environment,
        env_foo: Environment,
    ) {
        std::fs::write(
            series_with_handles.source.location().join("sentinel_file"),
            "",
        )
        .unwrap();

        let series_dst = series_with_handles.tempdir.path().join("new_series");
        let series =
            ExperimentSeries::create(&series_with_handles.source, series_dst.clone(), 1, true)
                .unwrap();

        assert_eq!(*series.location(), series_dst);

        // ensure one run per env
        let all_run_envs = series
            .runs()
            .unwrap()
            .iter()
            .map(|run| run.env().unwrap())
            .collect::<Vec<_>>();

        let mut expected_env_a1 = env_a1.clone();
        expected_env_a1.add_env(ENV_NAME_REPETITION.to_string(), "0".to_string());
        assert!(all_run_envs.contains(&expected_env_a1));

        let mut expected_env_foo = env_foo.clone();
        expected_env_foo.add_env(ENV_NAME_REPETITION.to_string(), "0".to_string());
        assert!(all_run_envs.contains(&expected_env_foo));

        assert_eq!(2, all_run_envs.len());

        // smoke-test that source dir is copied
        let sentinel_copy_path = series.location().join(SERIES_SRC_DIR).join("sentinel_file");
        assert!(sentinel_copy_path.is_file());
    }

    #[rstest]
    fn create_without_source_copy(
        series_with_handles: SeriesWithHandles,
        #[values(true, false)] copy_source: bool,
    ) {
        let series_dst = series_with_handles.tempdir.path().join("new_series");
        let series =
            ExperimentSeries::create(&series_with_handles.source, series_dst, 1, copy_source)
                .unwrap();

        assert_eq!(copy_source, series.location().join(SERIES_SRC_DIR).exists());
        assert_eq!(2, series.runs().unwrap().len());
    }

    #[rstest]
    fn create_already_exists(series_with_handles: SeriesWithHandles) {
        let existing_dir = series_with_handles.tempdir.path().join("hdhjasd");
        std::fs::create_dir(&existing_dir).unwrap();

        assert!(
            ExperimentSeries::create(&series_with_handles.source, existing_dir, 1, true).is_err()
        );
    }

    #[rstest]
    fn zero_repetitions(series_with_handles: SeriesWithHandles) {
        let series_dst = series_with_handles.tempdir.path().join("new_series");
        assert!(
            ExperimentSeries::create(&series_with_handles.source, series_dst.clone(), 0, true)
                .is_err()
        );
    }

    #[rstest]
    fn create_repetitions(
        series_with_handles: SeriesWithHandles,
        #[values(1, 2, 3, 4)] repetitions: u32,
    ) {
        let series_dst = series_with_handles.tempdir.path().join("new_series");
        let series =
            ExperimentSeries::create(&series_with_handles.source, series_dst, repetitions, true)
                .unwrap();

        assert_eq!(2 * repetitions as usize, series.runs().unwrap().len());
    }

    #[rstest]
    fn repetition_vars_injected(
        series_with_handles: SeriesWithHandles,
        #[values(1, 2, 3, 4)] repetitions: u32,
    ) {
        let series_dst = series_with_handles.tempdir.path().join("new_series");
        let series =
            ExperimentSeries::create(&series_with_handles.source, series_dst, repetitions, true)
                .unwrap();

        let mut all_repetition_env_vals = Vec::new();
        for run in series.runs().unwrap() {
            let env = run.env().unwrap();
            let repetition_val = env.get_env_val(ENV_NAME_REPETITION).unwrap().to_string();
            all_repetition_env_vals.push(repetition_val);
        }

        let mut expected_repetition_vals = (0..repetitions)
            .chain(0..repetitions)
            .map(|x| x.to_string())
            .collect::<Vec<String>>();

        expected_repetition_vals.sort();
        all_repetition_env_vals.sort();

        assert_eq!(expected_repetition_vals, all_repetition_env_vals);
    }

    #[rstest]
    fn smoke_read_status_from_disk(series_with_handles: SeriesWithHandles) {
        let series = &series_with_handles.series;
        let series_status = series.series_status().unwrap();
        assert_eq!(series.runs().unwrap().len(), series_status.total());
        assert_eq!(series.runs().unwrap().len(), series_status.not_started);
    }

    #[rstest]
    fn parse_from_disk(series_with_handles: SeriesWithHandles) {
        let loaded_series =
            ExperimentSeries::parse(series_with_handles.series.location().as_path()).unwrap();
        assert_eq!(loaded_series, series_with_handles.series);
    }

    #[rstest]
    fn execute_naive(series_with_handles: SeriesWithHandles) {
        let series = &series_with_handles.series;
        series.execute(true, false).unwrap();
        let series_status = series.series_status().unwrap();
        assert!(series_status.all_success());
    }

    #[rstest]
    #[traced_test]
    fn execute_failing(
        series_with_handles: SeriesWithHandles,
        #[values(true, false)] failfast: bool,
    ) {
        let series = &series_with_handles.series_fails;
        assert_ne!(series.runs().unwrap().len(), 1);

        // must fail
        assert!(!series.execute(failfast, false).unwrap().all_success());

        let status = series.series_status().unwrap();
        assert_eq!(series.runs().unwrap().len(), status.total());

        let expected_failed = match failfast {
            true => 1,
            false => series.runs().unwrap().len(),
        };
        let expected_not_started = match failfast {
            true => series.runs().unwrap().len() - 1,
            false => 0,
        };

        assert_eq!(expected_failed, status.failed);
        assert_eq!(expected_not_started, status.not_started);
    }

    #[rstest]
    fn execute_resume_not_started(series_with_handles: SeriesWithHandles) {
        let series = &series_with_handles.series;
        series.runs().unwrap().first().unwrap().execute().unwrap();

        let status = series.execute(true, true).unwrap();
        assert!(status.all_success());
    }

    #[rstest]
    fn execute_all_some_started(series_with_handles: SeriesWithHandles) {
        let series = &series_with_handles.series;
        series.runs().unwrap().first().unwrap().execute().unwrap();

        let expected_status = SeriesStatus {
            success: 1,
            not_started: series.runs().unwrap().len() - 1,
            ..SeriesStatus::default()
        };

        assert_eq!(expected_status, series.series_status().unwrap());

        // do not start if some are started, even if non-started remain
        let err = series.execute(false, false).unwrap_err();
        assert!(err.to_string().contains("started"));

        // nothing changed in state
        assert_eq!(expected_status, series.series_status().unwrap());
    }
}
