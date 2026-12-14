# Glossary

## Experiment files and directories
```bash
# experiment source directory
[experiment]/
  |-> .exomat_source
  |-> template/
  |    |-> run.sh
  |    \-> [...]
  |-> envs/
  |    |-> 0.env
  |    |-> foobar.env
  |    \-> [...]
  \-> [...]

# experiment series directory (the default name is shown)
[experiment]-YYYY-MM-DD-HH-MM-SS/
  |-> .exomat_series
  |   # backup of the experiment source
  |-> .src/
  |    |-> .exomat_source_copy
  |    |-> template/
  |    |    |-> run.sh
  |    |    \-> [...]
  |    |-> envs/
  |    |    \-> [...]
  |    \-> [...]
  |   # experiment runs
  \-> runs/
       |-> run[num]_env_[env_name]_rep[repetition]/
       |    |-> .exomat_run
       |    |-> run.sh
       |    |-> environment.env
       |    |-> exomat_source -> [original experiment source]
       |    |   # written when the run starts/finishes
       |    |-> out_exomat_start_timestamp
       |    |-> out_exomat_run_exit_code
       |    |   # experiment output
       |    |-> out_[var]
       |    \-> [...]
       \-> [...]
```

The marker files identify directories to `exomat`.
Commands such as `env` and `make-table` search the current directory and its parents for the appropriate marker, so they can also be invoked from a nested directory.

### Experiment Source
An experiment source is a directory whose name is the experiment's name.
Exomat makes no assumption about relationships between different experiment sources.

`template/` contains the files needed to run the experiment.
It must contain an executable `run.sh`, which is started for every experiment run.
The complete contents of `template/`, including additional files and subdirectories, are copied into each run directory.

Because these files are copied many times, `template/` should only contain files that define the run environment.
Large executables and input data should normally live outside the experiment source, although this is not enforced.

`envs/` contains one `[something].env` file per experiment run ("configuration").
The file name without its `.env` suffix becomes `[env_name]` in the run directory name.
Environment files contain assignments:

```bash
FOO=BAR
BLA=BLUB
```

Every experiment source has an `envs/` directory, even if it contains only one empty `.env` file.

### Experiment Series
Running an experiment produces an experiment series directory.
Its default name is `[experiment]-YYYY-MM-DD-HH-MM-SS`; `exomat run --output` can select another name.

The `.src/` directory is a backup copy of the experiment source.
It can be omitted with `exomat run --no-copy-source`.
Its `.exomat_source` marker is replaced by `.exomat_source_copy`, preventing the backup from accidentally being passed to `exomat run` as a source.
It is hidden to discourage modification, but remains writable so the series can be removed normally.
Runs are created from the original source, not from this backup.

The `runs/` directory contains one directory per environment and repetition.
Run names use zero-based numbers:
For 1000 runs, they run from `run000` through `run999`.
On generation, the runs are shuffled -- there is no connection between context and run number.
They are then executed from run 0 onwards.

Repetitions are annotated using non-padded, zero-based numbers.
For 100 repetitions they run from `rep0` through `rep99`.
They have no impact on execution order.

Each run contains a copy of `template/`, an `environment.env` file, and an `.exomat_run` marker.
The persisted environment includes `EXOMAT_REPETITION`.
`EXOMAT_EXP_SOURCE_DIR` is added only to the child process environment when the run starts; it is not written to `environment.env`.

Additionally, a symlink `exomat_source` is injected into every run, which points to the original experiment source.
It is therefore distinct from the series' `.src/` backup.

Execution writes two internal output files:
- `out_exomat_start_timestamp`: UTC Unix timestamp written immediately before the script starts
- `out_exomat_run_exit_code`: numeric exit code written after the script finishes

The script's stdout and stderr are forwarded as debug log messages.
To view them, appen `-v` to the exomat invocation.

## Logfile `exomat.log`
When calling `exomat run`, all log messages are written to `exomat.log` in the directory of the series.
(For `exomat run --trial`, `exomat.log` is placed in the generated run directory.)

## Output files and table rows
Files whose names start with `out_` contain values collected by `make-table`.
The remainder of the file name becomes the column name.
This also applies to the two internal output files described above.

An experiment run can generate multiple table rows (for example, multiple power readings during one run) by writing multiple newline-separated values to its `out_` files.
For example:

```bash
# run_[...]/out_duration
0
1
2
3

# run_[...]/out_value
42
69
420
67

# run_[...]/out_constant
hello world
```

Together with the run's environment variables, these files produce the following output rows:

| `duration` | `value` | `constant`    |
| ---------- | ------- | ------------- |
| 0          | 42      | ′hello world′ |
| 1          | 69      | ′hello world′ |
| 2          | 420     | ′hello world′ |
| 3          | 67      | ′hello world′ |

An `out_` file must contain either a single, or the maximum number of lines.
Vice-versa: Two multi-line files with different line counts will cause an error.
