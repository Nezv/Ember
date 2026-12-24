//! Ember: Claude Code worker threads on two accounts, their chat, the front door Masters use (the
//! `tandem` skill) and the accounts' usage. A module of Shell (`GitHub\Workstation\Desktop\Shell`): Shell's core adds
//! `Ember` to its module list, and the window reaches it through `module_call("ember", …)` and
//! `module_stream("ember", "chat", …)`. Ember knows nothing about the window beyond that contract
//! (`shell_contract`).

pub mod accounts;
pub mod catalog;
pub mod divisions;
pub mod chat;
pub mod evals;
pub mod flow;
pub mod folders;
pub mod hooks;
pub mod images;
pub mod import;
pub mod inherit;
pub mod items;
pub mod map;
pub mod mcp;
pub mod module;
pub mod persist;
pub mod places;
pub mod plan;
pub mod quotas;
pub mod reports;
pub mod threads;
pub mod tools;
pub mod turns;
pub mod usage;

pub use module::Ember;
