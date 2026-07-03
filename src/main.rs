use clap::Parser;
use log::{debug, error};
use std::process::ExitCode;

pub mod bin {
    pub mod cli_structure;
    pub mod completion;
    pub mod csv_helper;
    pub mod make_table;
    pub mod run;
    pub mod series;
    pub mod skeleton;
    pub mod summary;
    pub mod util;
}

// fixtures are not exported by exomat, hence they are re-imported here
#[cfg(test)]
pub mod test_fixtures;

// As test_fixtures uses `use super` to refer to the root in the exomat
// library crate, reimport all symbols from exomat, so this file (in this
// case `super` from `test_fixtures`s perspective) contains all required
// modules. Hacky, but it works.
//
// The alternative would be moving test_util into a fully stand-alone
// library crate, which would then involve workspaces, which is
// overkill just for testing.
#[cfg(test)]
use exomat::*;

use bin::cli_structure::{Cli, Commands};
use exomat::helper::errors::{Error, Result};

fn main() -> ExitCode {
    let args = Cli::parse();
    exomat::helper::logging::setup_global_logger(args.verbose);

    match run_main(args) {
        Err(err) => {
            error!("{err}");
            ExitCode::FAILURE
        }
        Ok(()) => ExitCode::SUCCESS,
    }
}

fn run_main(args: Cli) -> Result<()> {
    if let Some(pwd) = args.cd {
        debug!("changing pwd to {}", pwd.display());
        std::env::set_current_dir(pwd)?;
    }

    match args.subcommand {
        Commands::Run {
            experiment,
            trial,
            output,
            repetitions,
            no_copy_source,
            ff,
            no_ff,
        } => bin::run::main(
            experiment,
            trial,
            output,
            repetitions,
            no_copy_source,
            ff || !no_ff,
        ),
        Commands::Skeleton { experiment } => bin::skeleton::main(&experiment),
        Commands::Env {
            add,
            append,
            remove,
        } => exomat::harness::env::main(add, append, remove),
        Commands::MakeTable { output } => bin::make_table::main(output),
        Commands::Series { subcommand } => bin::series::main(subcommand),
        Commands::Summary {
            estimated_per_run,
            estimated_repetitions,
        } => bin::summary::main(estimated_per_run, estimated_repetitions),
        Commands::Completion { shell } => bin::completion::main(shell),
        Commands::CsvHelper {
            format,
            no_rm_default_env,
            input,
        } => bin::csv_helper::main(&input, format, no_rm_default_env),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn change_working_directory() {
        let workspace = tempfile::tempdir().unwrap();
        std::env::set_current_dir(workspace.path()).unwrap();

        // initialize experiment dir
        let args = Cli::parse_from(&["argv0", "skeleton", "exp_dir"]);
        run_main(args).unwrap();

        // no cd: does not work
        let args = Cli::parse_from(&["argv0", "env", "--add", "VAR", "1", "2", "3"]);
        assert!(run_main(args).is_err());

        // but works with cd into new dir
        let args = Cli::parse_from(&[
            "argv0", "-C", "exp_dir", "env", "--add", "VAR", "1", "2", "3",
        ]);
        run_main(args).unwrap();
    }
}
