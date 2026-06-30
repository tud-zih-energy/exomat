use chrono::{DateTime, Local};
use log::{debug, trace, warn};
use std::path::{Path, PathBuf};

use crate::helper::archivist::create_harness_file;
use crate::helper::errors::{Error, Result};
use crate::helper::fs_names::*;

/// Representation of an experiment source dir on disk
#[derive(Debug, Clone, PartialEq)]
pub struct ExperimentSource {
    dir: PathBuf,
}

impl ExperimentSource {
    /// Create a skeleton of an experiment source on disk
    pub fn create_skeleton(dir: PathBuf) -> Result<Self> {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;

        if dir.exists() {
            return Err(Error::HarnessCreateError {
                entry: dir.to_string_lossy().to_string(),
                reason: "can not create skeleton: path already exists".to_string(),
            });
        }

        debug!("creating dir");
        std::fs::create_dir_all(&dir)?;

        debug!("dumping run.sh");
        let template_dir = dir.join(SRC_TEMPLATE_DIR);
        std::fs::create_dir(&template_dir)?;

        let mut run_file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(true) // clippy...
            .write(true)
            .mode(0o755)
            .open(template_dir.join(SRC_RUN_FILE))?;
        run_file.write_all(include_bytes!("../harness/run.sh.template"))?;

        debug!("setting up initial env");
        // note: just create empty file, don't even bother using the wrappers
        let env_dir = dir.join(SRC_ENV_DIR);
        std::fs::create_dir(&env_dir)?;
        create_harness_file(&env_dir.join(SRC_ENV_FILE))?;

        debug!("done, adding marker file");
        create_harness_file(&dir.join(MARKER_SRC))?;

        Ok(Self { dir })
    }

    // ========================= getter ========================================

    /// A reference to the map of Environments with their file names as keys
    ///
    /// Stores the content of `[experiment]/SRC_ENV_DIR/`
    pub fn envs(&self) -> Result<crate::harness::env::EnvironmentLocationList> {
        let mut env_locations = crate::harness::env::EnvironmentLocationList::new();
        for entry in std::fs::read_dir(self.envs_dir())? {
            let entry = entry?;
            let path = entry.path();

            if !path.is_file() {
                warn!("non-file in envs dir; skipping");
                continue;
            }

            use crate::harness::env::Environment;
            trace!("loading env from {}", path.display());
            let env = Environment::try_from(&path)?;
            env_locations.insert(path, env);
        }

        Ok(env_locations)
    }

    /// Returns the directory name of the Experiment Source.
    pub fn name(&self) -> Result<String> {
        Ok(self
            .dir
            .file_name()
            .ok_or(Error::Empty(
                "experiment source had empty path, wtf?".to_string(),
            ))?
            .to_string_lossy()
            .to_string())
    }

    /// Location of the Experiment Source in the Filesystem
    pub fn location(&self) -> &PathBuf {
        &self.dir
    }

    pub fn template(&self) -> PathBuf {
        self.dir.join(SRC_TEMPLATE_DIR)
    }

    pub fn envs_dir(&self) -> PathBuf {
        self.dir.join(SRC_ENV_DIR)
    }

    /// read a ExperimentSource object from a path
    pub fn parse(dir: &Path) -> Result<Self> {
        let dir = dir.canonicalize()?;
        if !dir.join(MARKER_SRC).is_file() {
            return Err(Error::ReaderError {
                dir: dir.to_string_lossy().to_string(),
                reason: "marker file for source dir is missing".to_string(),
            });
        }

        Ok(Self { dir })
    }
}

// ========================== Display ==========================
impl std::fmt::Display for ExperimentSource {
    /// Prints a summary about this Experiment Source
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        fn duration_to_string(duration: std::time::SystemTime) -> String {
            let dt_now_local: DateTime<Local> = duration.clone().into();

            let format = "%d-%m-%Y %H:%M:%S";
            dt_now_local.format(&format).to_string()
        }

        let exp_name = self.name().map_err(|_| std::fmt::Error)?;

        if !self.dir.is_dir() {
            return Err(std::fmt::Error);
        }

        // metadata
        let meta = self
            .dir
            .metadata()
            .expect("Could not read Experiment Source metadata");

        let created_at = duration_to_string(
            meta.created()
                .expect("Could not read Experiment Source creation time"),
        );
        let modified = duration_to_string(
            meta.modified()
                .expect("Could not determine last modification time of Experiment Source"),
        );

        // content
        let envs = self.envs().map_err(|_| std::fmt::Error)?;
        let env_count = envs.len();

        let mut env_vars: Vec<&String> = envs
            .values()
            .map(|env_file| env_file.get_env_vars())
            .flatten()
            .collect();
        env_vars.sort();
        env_vars.dedup();

        write!(
            f,
            "[{exp_name}]\ncreated:       {}\nlast modified: {}\n\n[{exp_name}] environments\ncount:         {}\nvariables:     {:?}\n",
            created_at, modified, env_count, env_vars
        )
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    use std::fs::read_to_string;
    use tempfile::TempDir;
    use tracing_test::traced_test;

    #[test]
    #[traced_test]
    fn skeleton_regular() {
        let work_dir = TempDir::new().unwrap();
        let new_dir = work_dir.path().join("new_dir");
        let src = ExperimentSource::create_skeleton(new_dir.clone()).unwrap();

        assert!(new_dir.join("envs").is_dir());
        assert!(new_dir.join("envs").join("0.env").is_file());
        assert!(new_dir.join(MARKER_SRC).is_file());
        let run_file_path = new_dir.join("template").join("run.sh");
        assert!(run_file_path.is_file());
        let run_file_content = read_to_string(&run_file_path).unwrap();
        assert_eq!(run_file_content, include_str!("../harness/run.sh.template"));

        let envs = src.envs().unwrap();
        assert_eq!(1, envs.len());
    }

    #[test]
    fn skeleton_target_exists() {
        let existing_dir = TempDir::new().unwrap();
        let error =
            ExperimentSource::create_skeleton(existing_dir.path().to_path_buf()).unwrap_err();
        assert!(error.to_string().contains("exist"));
    }

    #[test]
    fn skeleton_parent_dirs_created() {
        let existing_dir = TempDir::new().unwrap();
        let full_path = existing_dir
            .path()
            .join("new_dir")
            .join("a")
            .join("b")
            .join("c");
        ExperimentSource::create_skeleton(full_path.clone()).unwrap();
        assert!(full_path.is_dir());
    }

    #[test]
    fn parse_skeleton() {
        let existing_dir = TempDir::new().unwrap();
        let dir = existing_dir.path().join("my_dir");
        ExperimentSource::create_skeleton(dir.clone()).unwrap();
        let parsed = ExperimentSource::parse(&dir).unwrap();
        assert_eq!(dir, parsed.dir);
    }

    #[test]
    fn parse_no_marker() {
        let existing_dir = TempDir::new().unwrap();
        let dir = existing_dir.path().join("my_dir");
        ExperimentSource::create_skeleton(dir.clone()).unwrap();
        std::fs::remove_file(dir.join(MARKER_SRC)).unwrap();
        let _ = ExperimentSource::parse(&dir).unwrap_err();
    }
}
