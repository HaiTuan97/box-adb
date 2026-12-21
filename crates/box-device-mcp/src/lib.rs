//! MCP (Model Context Protocol) stdio JSON-RPC 2.0 server for `box-*` devices.
//! Uses `box-client` fast socket (`UiAutomation` ~6ms, `GetFrame`, `InjectTouchFast`)
//! with automatic fallback to `box-adb` when the on-device agent is unavailable.

mod agent;
mod input;
mod jsonrpc;
mod operations;
mod session;
mod tool_definitions;
mod tools;
mod validate;

#[cfg(test)]
mod tests;

pub use agent::parse_agent_ui_json;
pub use input::send_text_via_remote;
pub use jsonrpc::{handle_json_rpc, print_help_if_requested, run_stdio};
pub use session::RemoteSessionPool;
pub use validate::{
    build_intent_cmd, validate_package_name, validate_push_remote_path, validate_readonly_shell,
};
