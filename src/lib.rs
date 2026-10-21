#![doc=include_str!("../README.md")]
#![doc=include_str!("../docs/glossary.md")]
#![doc=include_str!("../docs/build.md")]

pub mod harness {
    pub mod env;
}

pub mod experiment;

pub mod helper;

#[cfg(test)]
mod test_fixtures;

use helper::fs_names::*;
