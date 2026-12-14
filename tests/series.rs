use assert_cmd::pkg_name;
use exomat::experiment::{ExperimentSeries, ExperimentSource};
use exomat::helper::fs_names::{RUN_OUT_EXOMAT_RUN_EXIT_CODE, RUN_OUT_EXOMAT_START_TIMESTAMP};

#[test]
fn status_prints_run_counts() {
    let workspace = tempfile::tempdir().unwrap();
    let source = ExperimentSource::create_skeleton(workspace.path().join("source")).unwrap();
    let series =
        ExperimentSeries::create(&source, workspace.path().join("series"), 4, true).unwrap();
    let runs = series.runs().unwrap();

    std::fs::write(runs[1].location().join(RUN_OUT_EXOMAT_START_TIMESTAMP), "0").unwrap();

    for (run, exit_code) in [(&runs[2], 1), (&runs[3], 0)] {
        std::fs::write(run.location().join(RUN_OUT_EXOMAT_START_TIMESTAMP), "0").unwrap();
        std::fs::write(
            run.location().join(RUN_OUT_EXOMAT_RUN_EXIT_CODE),
            exit_code.to_string(),
        )
        .unwrap();
    }

    assert_cmd::Command::cargo_bin(pkg_name!())
        .unwrap()
        .arg("-C")
        .arg(series.location())
        .args(["series", "status"])
        .assert()
        .success()
        .stdout("1 not started/1 not finished/1 failed/1 success\n");
}
