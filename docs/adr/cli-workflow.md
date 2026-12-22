# Use default names for directories in CLI interface
## Context and Problem Statement
exomat is a toolsuite.
The various tools of this suite either (a) create or (b) modify an existing directory.
In some situations the directory to be created/modified can be inferred, while in others not.

> At the time of writing, tools (a) creating directories need an explicit name, while tools that (b) modify a directory infer this directory from the PWD.

## Decision Drivers
- The usage of all tools should be consistent, so it is easy to learn.
- Preferrably, use as little mandatory arguments as we can get away with.
- Avoid fixed directory names, as this turns the generated dirs into a monolith -- which is against the UNIX (-esque) philosophy that exomat follows.

## Considered Options
- Context-aware: Infer dir where possible from current directory, otherwise demand explicit argument
- Always state dir: Always expect a dir on cmdline, even where it could be inferred
- Use default dir names: Every command must accept a dir, but uses a default dir name.
- Do not copy series dir: When making a backup copy, skip series copies
- Enforce strict dir structure: Make a monolithic dir structure, such that relation

## Decision Outcome
Chosen option *Use default dir names* as it keeps the CLI usage small, is consistent, and in line with the original Unix(-esque) philosphy of exomat.

## Pros and Cons of the Options
The following table summarizes core arguments:

| Option                       | Consistent CLI usage | short CLI commands | exomat dirs lightweight | keeps exomat dirs tidy | structure of multiple dirs is... |
| ---------------------------- | -------------------- | ------------------ | ----------------------- | ---------------------- | -------------------------------- |
| Context-aware                | no                   | yes                | yes                     | yes                    | nudged                           |
| Always state dir             | yes                  | no                 | yes                     | yes                    | user-defined                     |
| Use default dir names        | yes                  | yes                | yes                     | yes                    | encouraged                       |
| Do not copy series dir       | yes                  | yes                | yes                     | no                     | optional                         |
| Enforce strict dir structure | yes                  | yes                | no                      | yes                    | enforced                         |


### Context-aware
essentially, current workflow

```bash
exomat skeleton mysrc
cd mysrc && exomat env --add FOO 1 2 3
# equivalent
exomat -C mysrc env --add FOO 1 2 3
exomat run mysrc
```

- Pro: established
- Pro: has inherent logic; creation of dirs needs argument (`exomat skeleton`, `exomat run`), while modification needs `cd` (`exomat env`, `exomat series`)
- Neutral: use `-C` argument for workaround
- Con: inconsistent between commands
    - remark: this is No.1 problem during onboarding

### Always state dir
every command always needs a dir

```bash
exomat skeleton mysrc
exomat env --add FOO 1 2 3 mysrc
exomat run mysrc
```

- Pro: consistent CLI usage
- Con: a *lot* of typing

### Use default dir names
Equivalent of Always state dir, but supply some default dir names

```bash
exomat skeleton # automatically creates dir `experiment`
exomat env --add FOO 1 2 3 # automatically uses dir `experiment`
exomat env --add FOO 1 2 3 experiment # equivalent
exomat run # automatically uses dir `experiment`

exomat skeleton second-exp # still works
exomat env --add FOO 1 2 3 second-exp
```

Maybe even add symlink to latest run by `exomat run`, such that `exomat make-table` can pick up on the latest run.

Remark: Depending on example use-cases we may ditch the current functionality of recognizing a series/run/source even when inside a child dir (i.e. `cd mysrc/template && exomat env` used to work, but maybe won't)

- Pro: consistent CLI usage
- Pro: would create consistent directory structures by default
- Pro: directories themselves are still lightweight
- Con: encourages a one-size-fits-all model, without enforcing it; may lead to users expecting (but not getting) a consistent structure

### Do not copy series dir
The core problem with `exomat run` not using the PWD is, that there is a backup copy of the entire source dir in the series dir.
Stacking multiple exomat dirs inside a source dir (using `cd source && exomat run`) would always backup all existing series.

One could instead just skip all series dirs when creating the backup, alleviating this problem.

- Pro: could allow consistent usage of CLI (by always using the current dir)
- Pro: simple to implement
- Con: backups are incomplete
- Con: enables mixing source and series dirs
- Con: would enable placing series *anywhere* inside source, possibly cluttering source dir

### Enforce strict dir structure
Always put all series, template, envs etc. in the same place.
E.g. create another dir `series/` next to `template/` and `envs/`.

- Pro: obvious structure
- Pro: simple to implement
- Pro: consistent and simplistic CLI usage
- Con: much less flexible in directory organization
- Con: leads to *fat* directories, which contain everything
