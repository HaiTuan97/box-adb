//! Tool dispatch: routes each MCP tool name to its family handler.

use serde_json::Value;

mod apps;
mod device;
mod host;
mod input;
mod screen_fs;
mod ui;

pub(crate) fn call_tool(name: &str, args: &Value) -> Result<Value, String> {
    match name {
        "box_device_status" | "box_device_apps" | "box_device_launch" => device::call(name, args),
        "box_ui_snapshot" | "box_ui_find" | "box_ui_tap" => ui::call(name, args),
        "box_key" | "box_text" | "box_swipe" | "box_long_press" => input::call(name, args),
        "box_screenshot" | "box_fs_list" | "box_fs_pull" | "box_shell" | "box_shell_ro"
        | "box_intent" | "box_device_force_stop" => screen_fs::call(name, args),
        "box_screen" | "box_fs_push" | "box_clipboard" | "box_device_list" | "box_device_pair"
        | "box_device_connect" | "box_device_disconnect" => host::call(name, args),
        "box_app_install" | "box_app_uninstall" | "box_logcat" | "box_reverse_list"
        | "box_reverse_add" | "box_reverse_remove" => apps::call(name, args),
        _ => Err(format!("unknown tool: {name}")),
    }
}

