//! Ember's core as Shell runs it: its own program, speaking Shell's contract over its input and
//! output. Nothing here may print to the output: that is the line to Shell.

use std::sync::Arc;

use ember_core::{Ember, chat::CliSpawner, threads::Core};

/// Threads that ran in Tandem's folder before it was split into Shell and Ember, each assigned by
/// hand to the project it belongs to now (`ember_core::inherit`).
const INHERITANCE: &str = include_str!("../data/inheritance.json");

fn main() {
    shell_contract::host::run(|ctx| {
        let core = Core::with_settings(ctx.data_dir.clone(), ctx.settings.clone(), Box::new(CliSpawner));
        Ok(Arc::new(Ember::new(core).inherit(INHERITANCE)?))
    });
}
