use exomat::helper::fs_names::EXOMAT_LOG;
use exomat::helper::logging::set_logfile;
use std::path::Path;
use tracing::{debug, error, trace};

pub(crate) fn maybe_attach_logging_to_dir(dir: &Path) {
    let log_path = dir.join(EXOMAT_LOG);
    debug!("also logging to logfile {}", log_path.display());

    match set_logfile(&log_path) {
        Ok(()) => trace!("attaching logfile successful"),
        Err(err) => error!("could not start logging to {}: {err}", log_path.display()),
    }
}
