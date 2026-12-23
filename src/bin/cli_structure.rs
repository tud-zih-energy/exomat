use clap::{Parser, Subcommand, ValueEnum};
use clap_complete::Shell;
use clap_verbosity_flag::{InfoLevel, Verbosity};
use std::path::PathBuf;

/// Tools for running experiments
///
/// Copyright (C) 2025 Tessa Todorowski
///
/// This program is free software: you can redistribute it and/or modify it under the terms of the GNU General Public License as published by the Free Software Foundation, either version 3 of the License, or (at your option) any later version.
///
/// This program is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the GNU General Public License for more details.
///
/// You should have received a copy of the GNU General Public License along with this program.  If not, see <https://www.gnu.org/licenses/>.
#[derive(Parser, Debug)]
#[command(version, name = "exomat")]
pub struct Cli {
    /// Run exomat as it were started in given path instead of current working directory
    #[arg(short = 'C', value_name = "PATH")]
    pub cd: Option<PathBuf>,

    /// Subcommand to execute
    #[clap(subcommand)]
    pub subcommand: Commands,

    #[command(flatten)]
    pub verbose: Verbosity<InfoLevel>,
}

/// A format into which CSV files can be transformed
#[derive(Debug, Clone, Copy, ValueEnum, PartialEq)]
pub enum CsvToFormat {
    /// out_ files
    Out,

    /// .env files
    Env,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Initializes a new (and empty) Experiment source folder.
    ///
    /// Uses the following structure:
    ///
    /// EXPERIMENT/
    ///   |-> .exomat_source [EMPTY]
    ///   |-> template/
    ///   |    \-> run.sh [FROM TEMPLATE, EXECUTABLE]
    ///   \-> envs/
    ///        \-> 0.env [EMPTY]
    #[command(verbatim_doc_comment)]
    Skeleton {
        /// Path to the experiment.
        ///
        /// Will create and populate an experiment source directory with this name.
        /// Automatically creates parent directories.
        #[clap()]
        experiment: PathBuf,
    },

    /// Handles env files in the current directory according to the template.
    ///
    /// Prints all environments as table if no modifications are given.
    Env {
        /// Adds a variable (first arg) with values (remaining args) to every .env
        /// file in the directory.
        ///
        /// Specify as many values as you want. Every value will result in new .env
        /// files being created, to generate every possible combination of the
        /// given values.
        ///
        /// For example, if `0.env` contains `FOO=bar` and `1.env`
        /// contains `FOO=foo` before you execute `exomat env --add BAZ 42 69`,
        /// the following files will be present after execution:
        /// - 0.env with `FOO=bar`, `BAZ=42`
        /// - 1.env with `FOO=foo`, `BAZ=42`
        /// - 2.env with `FOO=bar`, `BAZ=69`
        /// - 3.env with `FOO=foo`, `BAZ=69`
        /// > The order of files created does not necessarily represent reality
        #[arg(short = 'a', long, num_args = 2..)]
        add: Vec<Vec<String>>,

        /// Edits a variable (first arg) by changing it's values (remaining args) in every .env
        /// file in the directory.
        ///
        /// The variable has to be given in at least one .env file to be able to
        /// append any values.
        ///
        /// Specify as many values as you want. Values that were set prior to this call will
        /// not be deleted. If a given value is already set, it will be skipped.
        ///
        /// For example, if `0.env` contains `FOO=bar, BAR=42` and `1.env`
        /// contains `FOO=foo, BAR=42` before you execute `exomat env --append BAR 69`,
        /// the following files will be present after execution:
        /// - 0.env with `FOO=bar`, `BAR=42`
        /// - 1.env with `FOO=foo`, `BAR=42`
        /// - 2.env with `FOO=bar`, `BAR=69`
        /// - 3.env with `FOO=foo`, `BAR=69`
        /// > The order of files created does not necessarily represent reality
        #[arg(short = 'A', long, num_args = 2..)]
        append: Vec<Vec<String>>,

        /// Edits a variable (first arg) by removing it's values (remaining args)
        /// or the variable itself in every .env file in the directory.
        ///
        /// The variable has to be given in at least one .env file to be able to
        /// remove any values. The values also have to exist prior to calling this.
        ///
        /// Specify as many values as you want. Duplicate values will be skipped.
        ///
        /// For example, if `0.env` contains `FOO=bar, BAR=42` and `1.env`
        /// contains `FOO=foo, BAR=42` before you execute `exomat env --remove BAR`,
        /// the following files will be present after execution:
        /// - 0.env with `FOO=bar`
        /// - 1.env with `FOO=foo`
        /// > The order of these files does not necessarily represent reality
        #[arg(short = 'r', long, num_args = 1..)]
        remove: Vec<Vec<String>>,
    },

    /// Execute an experiment from an experiment directory
    ///
    /// Log messages are written to exomat.log in generated directory (also see --output).
    Run {
        /// Path to the experiment source to run.
        ///
        /// This is the path to a directory which has been created by `exomat skeleton`.
        #[clap()]
        experiment: PathBuf,

        /// Start a trial run of the experiment.
        ///
        /// Executes one run of an experiment with one randomly selected env combination.
        /// The resulting experiment run directory is created in the system temporary
        /// directory and remains there for inspection. Its exit status determines
        /// whether this command succeeds.
        ///
        /// Custom output directories and repetition is incompatible.
        #[arg(short = 't', long, default_value_t = false, conflicts_with_all = ["output", "repetitions"])]
        trial: bool,

        /// Output folder.
        ///
        /// Sets a specific output directory instead of default `[experiment]-YYYY-MM-DD-HH-MM-SS`.
        #[arg(short = 'o', long)]
        output: Option<PathBuf>,

        /// Number of runs per environment.
        ///
        /// This defines the number of directories inside the `[output]/runs/`
        /// directory. Each repetition will create a folder in the format `run_[env_name]_rep[Number]`.
        /// This format cannot be customized.
        #[arg(short = 'r', long, default_value_t = 1)]
        repetitions: u32,

        /// Skip copying the experiment source into the series directory.
        #[arg(long, default_value_t = false)]
        no_copy_source: bool,

        /// Stop the experiment after the first failed run (default).
        #[arg(long, conflicts_with = "no_ff")]
        ff: bool,

        /// Continue running remaining environments after a failed run.
        #[arg(long, conflicts_with = "ff")]
        no_ff: bool,
    },

    /// Parses values from multiple output files into one file.
    ///
    /// Uses pwd as a starting point.
    ///
    /// For correct parsing: location / name of your output files need to conform to
    /// this format: ./runs/run_*/out_*
    MakeTable {
        /// Where to store the generated csv file
        ///
        /// By default, will derive name based on name of series dir.
        /// Supply /dev/stdout to print to stdout.
        #[arg(short = 'o', long)]
        output: Option<PathBuf>,
    },

    /// Convert a CSV file to exomat files
    ///
    /// Use the -C option to select a different output location. (Note that -C affects the
    /// interpreation of the given input!)
    ///
    /// ## Format `--format out`
    /// Generate one out_ file per column in CSV.
    ///
    /// Can be used to make a CSV file produced by a single env available to make-table.
    /// E.g., your template/run.sh may contain:
    ///
    /// ```bash
    /// ./exomat_source/helpers/my-program --duration $DURATION --option $OPTION --csv-output my-data.csv
    /// exomat csv-helper --format out --input my-data.csv
    /// ```
    ///
    /// out_ files will be created in current directory.
    ///
    /// ## Format `--format env`
    /// Generate one .env file per row in CSV.
    ///
    /// Will generate new extra environments, old ones will not be touched!
    /// (Exception: *iff* there is only the default environment from exomat skeleton, it will be
    /// removed. See --no-rm-default-env)
    ///
    /// Will detect location of envs based on current pwd.
    #[command(verbatim_doc_comment)]
    CsvHelper {
        /// Format into which the csv file should be transformed
        #[arg(long, short, alias = "to", default_value = "out")]
        format: CsvToFormat,

        /// Keep default-created 0.env when using --format env
        ///
        /// By default exomat skeleton creates an environment 0.env.
        /// *Iff* there is only this default env, it is destroyed, unless --no-rm-default-env is
        /// given.
        ///
        /// In general, --format env only adds new envs, and leaves old envs untouched.
        /// 0.env is the exception, which can be disabled with --no-rm-default-env.
        #[arg(long, default_value_t = false)]
        no_rm_default_env: bool,

        /// CSV file to read
        #[arg(long, short, default_value = "/dev/stdin")]
        input: PathBuf,
    },

    /// Commands to interact with an existing series spawned by exomat run
    ///
    /// Finds series based on current pwd.
    /// Use -C option to select a different series.
    Series {
        #[clap(subcommand)]
        subcommand: SeriesCommand,
    },

    /// Commands to interact with an existing source spawned by exomat skeleton
    ///
    /// Finds source based on current pwd.
    /// Use -C option to select a different source.
    Source {
        #[clap(subcommand)]
        subcommand: SourceCommand,
    },

    /// Generate exomat autocompletions
    ///
    /// Autocompletion will be printed to stdout. Example usage for bash:
    /// `source <(exomat completion)`
    ///
    /// `exomat completion > /usr/share/bash-completion/completions/exomat.bash`
    /// (open new shell afterwards)
    Completion {
        /// Shell to generate for
        ///
        /// Tries to use current shell by default.
        shell: Option<Shell>,
    },
}

#[derive(Debug, Subcommand)]
pub enum SeriesCommand {
    /// Continue execution of not-started runs
    Resume {
        /// Stop the experiment after the first failed run (default).
        #[arg(long, conflicts_with = "no_ff")]
        ff: bool,

        /// Continue running remaining environments after a failed run.
        #[arg(long, conflicts_with = "ff")]
        no_ff: bool,
    },

    /// Reset run status to "not-started" of all non-succeful run
    ///
    /// Note that only the stored state is reset.
    /// All other files are left as-is!
    ///
    /// This should only be used when your run.sh script is idempotent towards failures!
    ResetStatus,

    /// Print series status
    Status,
}

#[derive(Debug, Subcommand)]
pub enum SourceCommand {
    /// Information about an experiment Source.
    Summary {
        /// Print an estimated run time for the entire experiment Source.
        ///
        /// Provide your own estimation for how long one run takes.
        ///
        /// If you provide a list, each one will be used to calculate the run time.
        /// If you don't, a small selection of possibilities will be printed.
        #[arg(short = 'e', long, value_name = "SECONDS", default_values_t = [1, 10, 60], value_delimiter = ' ', num_args = 1..)]
        estimated_per_run: Vec<u64>,

        /// Print an estimated run time for the entire experiment Source.
        ///
        /// Provide how many repetitions per run your expect.
        #[arg(short = 'r', long, value_name = "COUNT", default_value_t = 1)]
        estimated_repetitions: u64,
    },
}
