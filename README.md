# exomat
The `exomat` (experiment-o-matic) is a simple tool for organized creation and running of experiments.

At its core, `exomat` replaces for-loops to iterate over parameters.
The files for each invocation are recorded and stored for later reference.
Various related tooling is included, e.g. for managing parameters and compiling all results.

Download a binary from the [releases page](https://github.com/tud-zih-energy/exomat/releases) or install with `cargo install --git https://github.com/tud-zih-energy/exomat`.

## Overview
`exomat` is a suite of tools for the entire experiment lifecycle:

- `skeleton`: Create a new experiment
- `env`: Modify environment variables/parameters available in experiments
- `run`: Execute an experiment
- `make-table`: Collect all results into a CSV file
- `csv-helper`: Convert CSV data into `out_` files or experiment environments
- `series`: Helper to interact with existing (e.g. interrupted) invocations of `exomat run`
- `completion`: Generate shell completions

also see `--help`

## Usage Example
### Setup Experiment
```bash
# load completions
$ source <(exomat completion)

# create experiment source
$ exomat skeleton loadavg
[...]

# run.sh is the entry point for your script
# the entire template directory will be replicated for each experiment configuration
$ cat <<EOF >loadavg/template/run.sh
#!/usr/bin/env bash
set -euo pipefail
mpirun -n $NCPUS -- ~/my_benchmark
EOF
```

### Configure Parameters
```bash
# from inside loadavg dir
$ exomat env --add NCPUS 1 2 3 4

# call without arguments to show all configurations
$ exomat env
[2025-02-31 13:33:37.420] [info] 4 env files found
┌───────┬───────┐
│ file  │ NCPUS │
├───────┼───────┤
│ 0.env │ 1     │
│ 1.env │ 2     │
│ 2.env │ 3     │
│ 3.env │ 4     │
└───────┴───────┘
```

> Using the `-C` flag makes `exomat` change into the given dir before doing anything else.
> You can run:
> ```bash
> exomat skeleton loadavg # perhaps edit loadavg/template/run.sh
> exomat -C loadavg env --add NCPUS 1 2 3 4
> ```
>
> Note that all paths passed to exomat will be interpreted from the dir given via `-C` as well!

### Run Experiment
The directory `template/` will be cloned for each env file (and repetition).
The environment variables will be loaded, and then `run.sh` executed from this new directory.

```bash
# test a random configuration
# (creates one run directory in the system temporary directory)
$ exomat run loadavg --trial
[...]

# actually run experiment
$ exomat run loadavg --repetitions 3
[...]
[00:00:00] [===================>] 12/12 (0s)

# there is now one dir per configuration and repetition in `runs`
$ ls loadavg-2025-02-31-13-33-37/runs
run_0_rep0 run_0_rep1 run_0_rep2 run_1_rep0 [...]
```

By default, the experiment source is copied to `.src/` in the series directory.
Pass `--no-copy-source` to `exomat run` to skip this copy.

### Collect Results
If the `run.sh` creates a file `out_myvar`, its content can be extracted with `exomat make-table`.
Variables configured via `exomat env` will automatically be included.

```bash
$ cd loadavg-2025-02-31-13-33-37
$ exomat make-table
[2025-02-31 13:33:37.420] [info] table written to /tmp/loadavg-2025-02-31-13-33-37/loadavg-2025-02-31-13-33-37.csv

$ cat loadavg-2025-02-31-13-33-37.csv
EXOMAT_REPETITION,NCPUS,exomat_run_exit_code,exomat_start_timestamp,myvar
0,1,0,1765353200,value
[...]
```

The internal start timestamp and exit code are also stored as `out_` files, so they
appear in the CSV. If a column is missing from some rows, its value there is `NA`.
An empty `out_` file will be omitted in its entirety.

### Resume a Partially Failed Series
From **inside the series directory**, interrupted runs can be resumed using:

```bash
exomat series reset-status
exomat series resume
```

`reset-status` marks failed and unfinished runs as not started, but leaving successful runs and all output files untouched.
Only use if your `run.sh` can safely handle files left by the previous attempt.
`resume` then executes all not-started runs and skips runs that already succeeded.

Use `exomat series status` to print the series overall status.

> Use `exomat -C SERIES_DIR series ...` from outside a series dir.

## Reserved Environment Variables
Some environment variable names are reserved by `exomat`. When running an
experiment `exomat` will silently overwrite them:

| Var                      | Content                                                                 |
| ------------------------ | ----------------------------------------------------------------------- |
| `$EXOMAT_REPETITION`     | Zero-based repetition number of the experiment run                      |
| `$EXOMAT_EXP_SOURCE_DIR` | Absolute path to the original exomat source directory                   |

`EXOMAT_REPETITION` is persisted in each run's `environment.env`.
`EXOMAT_EXP_SOURCE_DIR` is only added to the environment of the running script (i.e., not stored in `environment.env`).
Additionally, an `exomat_source` symlink is placed inside every run directory,
pointing to the original source it was spawned from.

## Logging
The amount of log content on your console can be configured using the `-v` or `-q` flag.
Specify `-v` multiple times to increase verbosity.

Stdout and stderr from `run.sh` are forwarded as debug log messages, so use `-v` to display them.

## Contributing
Install pre-commit hooks with `pre-commit install`.

Run tests using `cargo nextest run`.

> Vanilla `cargo test` is **not supported*.

## License
`exomat` is available under GPLv3+ (GPL-3.0-or-later).
