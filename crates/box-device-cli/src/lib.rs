//! `box-adb` CLI library: device daemon, record/replay and shell helpers.

pub mod daemon;
pub mod record;
pub mod server;
pub mod shm;

mod agent;
mod alias;
mod commands;
mod help;
mod mode_switch;
mod run;
mod target;
mod ui;

#[cfg(test)]
mod tests;

pub use help::usage;
pub use mode_switch::{ModeSwitch, parse_mode_switch};
pub use run::{replay_actions, run, run_legacy, run_with_prog};

pub(crate) use agent::connect_remote;
pub(crate) use alias::save_aliases;
pub(crate) use help::subcommand_help_pub;
pub(crate) use target::parse_wlan_ip_pub;
