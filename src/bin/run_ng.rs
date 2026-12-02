use super::cli_structure::RunNgArgs;
use exomat::helper::errors::Result;

pub fn main(_args: RunNgArgs) -> Result<()> {
    todo!()
}

// /// Build the filepath to a new series directory.
// ///
// /// The name will be derived from the experiment name and the current date and time.
// ///
// /// ## Errors
// /// - returns an `IoError` if the current directory is inaccessable
// pub fn generate_series_filepath(exp_source: &Path) -> Result<PathBuf> {
//     todo!("move into binary");
//     let format = format!("{}-%Y-%m-%d-%H-%M-%S", file_name_string(exp_source));
//     let dirname = PathBuf::from(Local::now().format(&format).to_string());
//     Ok(std::env::current_dir()?
//         .canonicalize()?
//         .join(&dirname)
//         .to_path_buf())
// }
