//! Device alias store helpers.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub(crate) fn save_aliases(path: &Path, map: &BTreeMap<String, String>) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut out = String::from("# box-remote device aliases (alias=serial)\n");
    for (k, v) in map {
        out.push_str(&format!("{k}={v}\n"));
    }
    fs::write(path, out).map_err(|e| e.to_string())
}
