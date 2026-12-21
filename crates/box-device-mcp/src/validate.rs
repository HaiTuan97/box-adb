//! Argument validation and shell-command builders.

use box_ui::Rect;
use serde_json::{Value, json};

pub(crate) fn general_shell_disabled() -> bool {
    std::env::var_os("BOX_REMOTE_READ_ONLY_SHELL").is_some()
}

pub(crate) fn snapshot_nodes(nodes: Vec<box_proto::UiNodeBin>) -> Vec<Value> {
    nodes
        .into_iter()
        .filter(|node| node.clickable || !node.text.is_empty() || !node.desc.is_empty())
        .map(|node| {
            let [left, top, right, bottom] = node.bounds;
            json!({
                "id": node.id, "text": node.text, "desc": node.desc, "clickable": node.clickable,
                "center": Rect { left, top, right, bottom }.center(),
            })
        })
        .collect()
}

fn validate_no_shell_meta(s: &str, field: &str) -> Result<(), String> {
    if s.chars()
        .any(|c| matches!(c, ';' | '|' | '&' | '>' | '<' | '$' | '`' | '\n' | '\r' | '\0'))
    {
        return Err(format!("unsafe shell characters in '{field}'"));
    }
    Ok(())
}

fn validate_intent_data(s: &str) -> Result<(), String> {
    if s.chars()
        .any(|c| matches!(c, ';' | '|' | '>' | '<' | '`' | '\n' | '\r' | '\0'))
    {
        return Err("unsafe shell characters in 'data'".to_owned());
    }
    Ok(())
}

fn validate_component_name(comp: &str) -> Result<(), String> {
    let Some((pkg, cls)) = comp.split_once('/') else {
        return Err(format!("invalid component '{comp}'; expected <package>/<class>"));
    };
    validate_package_name(pkg)?;
    let valid_cls = !cls.is_empty()
        && !cls.contains("..")
        && cls
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'$'));
    if !valid_cls {
        return Err(format!("invalid component class in '{comp}'"));
    }
    Ok(())
}

fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

pub fn build_intent_cmd(args: &Value) -> Result<String, String> {
    let action = args
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or("android.intent.action.VIEW");
    if !matches!(
        action,
        "android.intent.action.VIEW" | "android.intent.action.MAIN" | "android.intent.action.SEND"
    ) {
        return Err(format!("disallowed intent action: {action}"));
    }
    let mut cmd = format!("am start -W -a {}", sh_quote(action));
    if let Some(data) = args.get("data").and_then(Value::as_str) {
        validate_intent_data(data)?;
        cmd.push_str(&format!(" -d {}", sh_quote(data)));
    }
    if let Some(comp) = args.get("component").and_then(Value::as_str) {
        validate_component_name(comp)?;
        cmd.push_str(&format!(" -n {}", sh_quote(comp)));
    }
    if let Some(extras) = args.get("extras") {
        for (key, value) in extras.as_object().ok_or("extras must be an object")? {
            validate_no_shell_meta(key, "extra name")?;
            if key.is_empty() {
                return Err("extra name cannot be empty".into());
            }
            let (flag, value) = match value {
                Value::Bool(value) => ("--ez", value.to_string()),
                Value::String(value) if !value.contains('\0') => ("--es", sh_quote(value)),
                Value::Number(value) => {
                    if let Some(n) = value.as_i64() {
                        (if i32::try_from(n).is_ok() { "--ei" } else { "--el" }, n.to_string())
                    } else {
                        let n = value.as_f64().ok_or("invalid numeric extra")? as f32;
                        if !n.is_finite() || !value.is_f64() {
                            return Err("numeric extra is out of range".into());
                        }
                        ("--ef", n.to_string())
                    }
                }
                _ => return Err("extras support strings, numbers and booleans".into()),
            };
            cmd.push_str(&format!(" {flag} {} {value}", sh_quote(key)));
        }
    }
    if let Some(pkg) = args.get("package").and_then(Value::as_str) {
        validate_package_name(pkg)?;
        cmd.push_str(&format!(" {}", sh_quote(pkg)));
    }
    Ok(cmd)
}

pub fn validate_readonly_shell(cmd: &str) -> Result<String, String> {
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return Err("empty command".to_owned());
    }
    validate_no_shell_meta(trimmed, "cmd")?;
    let args = shlex::split(trimmed).ok_or("invalid shell arguments")?;
    let tokens: Vec<&str> = args.iter().map(String::as_str).collect();
    let allowed = match tokens.as_slice() {
        ["wm", "size" | "density"]
        | ["getprop"]
        | ["getprop", _]
        | ["uname", ..]
        | ["dumpsys", "account"]
        | ["dumpsys", "window"]
        | ["dumpsys", "window", "displays" | "windows" | "policy" | "tokens" | "animator" | "lastanr"]
        | ["pm", "list", "packages", ..]
        | ["settings", "get", "global" | "secure" | "system", _]
        | ["pidof", _] => true,
        ["pgrep", arg] => !arg.starts_with('-'),
        ["content", "query", "--uri", uri] => uri.starts_with("content://"),
        _ => false,
    };
    if !allowed || args.iter().any(|token| token.contains('\0')) {
        return Err("command not in read-only whitelist".into());
    }
    Ok(args.iter().map(|arg| {
        if !arg.is_empty() && arg.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-.:/".contains(&b)) {
            arg.clone()
        } else {
            sh_quote(arg)
        }
    }).collect::<Vec<_>>().join(" "))
}

pub fn validate_package_name(pkg: &str) -> Result<&str, String> {
    if pkg.is_empty()
        || !pkg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_')
    {
        return Err(format!("invalid Android package name: {pkg}"));
    }
    Ok(pkg)
}

pub fn validate_push_remote_path(path: &str) -> Result<&str, String> {
    if !(path.starts_with("/sdcard/") || path.starts_with("/data/local/tmp/"))
        || path.contains("..")
    {
        return Err(format!(
            "remote_path must be under /sdcard/ or /data/local/tmp/: {path}"
        ));
    }
    Ok(path)
}
