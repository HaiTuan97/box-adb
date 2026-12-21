//! MCP tool catalog (name, description and JSON schema).

use serde_json::{Value, json};

use crate::validate::general_shell_disabled;

pub(crate) fn tool_definitions() -> Value {
    let mut tools = json!([
        {
            "name": "box_device_status",
            "description": "Get connected Android device status (serial, model, Android version, Wi-Fi IP).",
            "inputSchema": {
                "type": "object",
                "properties": { "serial": { "type": "string" } }
            }
        },
        {
            "name": "box_device_apps",
            "description": "List installed third-party packages on the Android device.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "filter": { "type": "string" },
                    "serial": { "type": "string" }
                }
            }
        },
        {
            "name": "box_device_launch",
            "description": "Launch an Android app by package name.",
            "inputSchema": {
                "type": "object",
                "required": ["package"],
                "properties": {
                    "package": { "type": "string" },
                    "serial": { "type": "string" }
                }
            }
        },
        {
            "name": "box_ui_snapshot",
            "description": "Snapshot the active window, optionally refreshing the Android cache.",
            "inputSchema": {
                "type": "object",
                "properties": { "serial": { "type": "string" }, "refresh": { "type": "boolean", "default": false } }
            }
        },
        {
            "name": "box_ui_find",
            "description": "Early-exit search for a UI node on-device via UiAutomation (~7ms).",
            "inputSchema": {
                "type": "object",
                "required": ["query"],
                "properties": {
                    "query": { "type": "string" },
                    "serial": { "type": "string" }
                }
            }
        },
        {
            "name": "box_ui_tap",
            "description": "Tap a UI element by selector (id_suffix, text_contains, desc_contains) or explicit (x, y) via fast pipelined touch.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id_suffix": { "type": "string" },
                    "text_contains": { "type": "string" },
                    "desc_contains": { "type": "string" },
                    "x": { "type": "integer" },
                    "y": { "type": "integer" },
                    "serial": { "type": "string" }
                }
            }
        },
        {
            "name": "box_key",
            "description": "Send an Android keycode (4=Back, 3=Home, 66=Enter, 67=Del) with optional modifiers (ctrl, shift, alt, meta).",
            "inputSchema": {
                "type": "object",
                "required": ["keycode"],
                "properties": {
                    "keycode": { "type": "integer" },
                    "modifiers": { "type": "array", "items": { "type": "string", "enum": ["ctrl", "shift", "alt", "meta"] } },
                    "metastate": { "type": "integer" },
                    "serial": { "type": "string" }
                }
            }
        },
        {
            "name": "box_text",
            "description": "Type/paste UTF-8 text (Vietnamese, English, mixed, emoji) via clipboard without Gboard Telex distortion.",
            "inputSchema": {
                "type": "object",
                "required": ["text"],
                "properties": {
                    "text": { "type": "string" },
                    "paste": { "type": "boolean", "default": true },
                    "clear_first": { "type": "boolean", "default": false },
                    "serial": { "type": "string" }
                }
            }
        },
        {
            "name": "box_swipe",
            "description": "Swipe by direction (up, down, left, right) or exact coordinates (from: {x,y}, to: {x,y}, duration_ms).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "direction": { "type": "string", "enum": ["up", "down", "left", "right"] },
                    "from": { "type": "object", "required": ["x", "y"], "properties": { "x": { "type": "integer" }, "y": { "type": "integer" } } },
                    "to": { "type": "object", "required": ["x", "y"], "properties": { "x": { "type": "integer" }, "y": { "type": "integer" } } },
                    "duration_ms": { "type": "integer", "default": 300 },
                    "serial": { "type": "string" }
                }
            }
        },
        {
            "name": "box_long_press",
            "description": "Long-press at exact (x, y) coordinates for duration_ms (default 600ms).",
            "inputSchema": {
                "type": "object",
                "required": ["x", "y"],
                "properties": {
                    "x": { "type": "integer" },
                    "y": { "type": "integer" },
                    "duration_ms": { "type": "integer", "default": 600 },
                    "serial": { "type": "string" }
                }
            }
        },
        {
            "name": "box_screenshot",
            "description": "Capture an on-demand screenshot (GetFrame fast socket or screencap fallback) and write to save_path. max_size defaults to 0 (native 1:1 pixels); pass e.g. 720 for a smaller fast preview.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "save_path": { "type": "string" },
                    "max_size": { "type": "integer", "default": 0 },
                    "serial": { "type": "string" }
                }
            }
        },
        {
            "name": "box_fs_list",
            "description": "List files and directories on the Android device via sync:LIST.",
            "inputSchema": {
                "type": "object",
                "required": ["path"],
                "properties": {
                    "path": { "type": "string" },
                    "serial": { "type": "string" }
                }
            }
        },
        {
            "name": "box_fs_pull",
            "description": "Download a file from the Android device to local save_path via sync:RECV.",
            "inputSchema": {
                "type": "object",
                "required": ["remote_path", "save_path"],
                "properties": {
                    "remote_path": { "type": "string" },
                    "save_path": { "type": "string" },
                    "serial": { "type": "string" }
                }
            }
        },
        {
            "name": "box_shell",
            "description": "Execute a shell command via persistent device-agent socket (in-RAM getprop + persistent sh).",
            "inputSchema": {
                "type": "object",
                "required": ["cmd"],
                "properties": {
                    "cmd": { "type": "string" },
                    "serial": { "type": "string" }
                }
            }
        },
        {
            "name": "box_shell_ro",
            "description": "Execute a whitelisted read-only shell command (getprop, dumpsys account/window, pm list packages, wm size/density, settings get, content query).",
            "inputSchema": {
                "type": "object",
                "required": ["cmd"],
                "properties": {
                    "cmd": { "type": "string" },
                    "serial": { "type": "string" }
                }
            }
        },
        {
            "name": "box_intent",
            "description": "Launch an Android VIEW/MAIN/SEND intent or deep link safely.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": { "type": "string", "default": "android.intent.action.VIEW" },
                    "data": { "type": "string" },
                    "extras": { "type": "object", "additionalProperties": { "type": ["string", "number", "boolean"] } },
                    "package": { "type": "string" },
                    "component": { "type": "string" },
                    "serial": { "type": "string" }
                }
            }
        },
        {
            "name": "box_device_force_stop",
            "description": "Force-stop an Android app package (optionally clear app data).",
            "inputSchema": {
                "type": "object",
                "required": ["package"],
                "properties": {
                    "package": { "type": "string" },
                    "clear_data": { "type": "boolean", "default": false },
                    "confirm": { "type": "boolean", "default": false },
                    "serial": { "type": "string" }
                }
            }
        },
        {
            "name": "box_screen",
            "description": "Control screen power/wake state (on, off, wake), stay_awake, and swipe-to-unlock.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "state": { "type": "string", "enum": ["on", "off", "wake"] },
                    "stay_awake": { "type": "boolean" },
                    "unlock": { "type": "boolean", "default": false },
                    "serial": { "type": "string" }
                }
            }
        },
        {
            "name": "box_fs_push",
            "description": "Upload a local file to /sdcard/ or /data/local/tmp/ on the device via sync:SEND.",
            "inputSchema": {
                "type": "object",
                "required": ["local_path", "remote_path"],
                "properties": {
                    "local_path": { "type": "string" },
                    "remote_path": { "type": "string" },
                    "serial": { "type": "string" }
                }
            }
        },
        {
            "name": "box_clipboard",
            "description": "Read (get=true) or write (set=...) the Android device clipboard via IClipboard.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "get": { "type": "boolean", "default": false },
                    "set": { "type": "string" },
                    "paste": { "type": "boolean", "default": false },
                    "serial": { "type": "string" }
                }
            }
        },
        {
            "name": "box_device_list",
            "description": "List connected Android devices with serial, alias, model, state, and transport (usb/wifi).",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "box_device_pair",
            "description": "Pair with an Android 11+ device over Wireless Debugging (host:pair).",
            "inputSchema": {
                "type": "object",
                "required": ["addr", "pairing_code"],
                "properties": {
                    "addr": { "type": "string" },
                    "pairing_code": { "type": "string" }
                }
            }
        },
        {
            "name": "box_device_connect",
            "description": "Connect to a networked ADB device over Wi-Fi (host:connect).",
            "inputSchema": {
                "type": "object",
                "required": ["addr"],
                "properties": { "addr": { "type": "string" } }
            }
        },
        {
            "name": "box_device_disconnect",
            "description": "Disconnect a networked ADB Wi-Fi device (host:disconnect).",
            "inputSchema": {
                "type": "object",
                "required": ["addr"],
                "properties": { "addr": { "type": "string" } }
            }
        },
        {
            "name": "box_app_install",
            "description": "Install or update an APK on the device (keeps app data by default).",
            "inputSchema": {
                "type": "object",
                "required": ["local_path"],
                "properties": {
                    "local_path": { "type": "string" },
                    "keep_data": { "type": "boolean", "default": true },
                    "serial": { "type": "string" }
                }
            }
        },
        {
            "name": "box_app_uninstall",
            "description": "Uninstall an app package on the device (requires confirm=true).",
            "inputSchema": {
                "type": "object",
                "required": ["package"],
                "properties": {
                    "package": { "type": "string" },
                    "keep_data": { "type": "boolean", "default": false },
                    "confirm": { "type": "boolean", "default": false },
                    "serial": { "type": "string" }
                }
            }
        },
        {
            "name": "box_logcat",
            "description": "Read bounded logcat lines from the device and cleanly close the stream.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "filter": { "type": "string" },
                    "lines": { "type": "integer", "default": 50 },
                    "timeout_ms": { "type": "integer", "default": 400 },
                    "serial": { "type": "string" }
                }
            }
        },
        {
            "name": "box_reverse_list",
            "description": "List active ADB reverse port mappings on the device.",
            "inputSchema": {
                "type": "object",
                "properties": { "serial": { "type": "string" } }
            }
        },
        {
            "name": "box_reverse_add",
            "description": "Create an ADB reverse port mapping from device remote spec to host local spec.",
            "inputSchema": {
                "type": "object",
                "required": ["remote", "local"],
                "properties": {
                    "remote": { "type": "string" },
                    "local": { "type": "string" },
                    "serial": { "type": "string" }
                }
            }
        },
        {
            "name": "box_reverse_remove",
            "description": "Remove an ADB reverse port mapping on the device.",
            "inputSchema": {
                "type": "object",
                "required": ["remote"],
                "properties": {
                    "remote": { "type": "string" },
                    "serial": { "type": "string" }
                }
            }
        }
    ]);
    if general_shell_disabled() {
        tools
            .as_array_mut()
            .unwrap()
            .retain(|tool| tool["name"] != "box_shell" && tool["name"] != "box_reverse_add");
    }
    tools
}
