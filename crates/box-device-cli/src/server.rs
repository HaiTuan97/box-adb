//! ADB server discovery, auto-start and Platform Tools lookup.

use std::collections::BTreeMap;
use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use box_adb::AdbClient;

const ADAPTER_ACTIVE: &str = "BOX_ADB_ADAPTER_ACTIVE";

/// Build a Platform Tools invocation that inherits the selected server.
pub fn platform_adb_command(
    args: Vec<OsString>,
    aliases: &BTreeMap<String, String>,
) -> Result<Command, String> {
    if env::var_os(ADAPTER_ACTIVE).is_some() {
        return Err("recursive Platform Tools adapter invocation".to_owned());
    }
    let mut command = Command::new(platform_adb()?);
    command.args(args).env(ADAPTER_ACTIVE, "1");
    if let Ok(env_serial) = env::var("ANDROID_SERIAL")
        && let Some(resolved) = aliases.get(&env_serial)
    {
        command.env("ANDROID_SERIAL", resolved);
    }
    Ok(command)
}

/// Locate the Platform Tools `adb` executable, skipping box-adb itself.
pub fn platform_adb() -> Result<PathBuf, String> {
    let this = env::current_exe()
        .and_then(fs::canonicalize)
        .map_err(|error| error.to_string())?;
    let configured = env::var_os("BOX_ADB_ADB_PATH");
    let adb_name = if cfg!(windows) { "adb.exe" } else { "adb" };
    let path = env::var_os("PATH").unwrap_or_default();
    let mut candidates = env::split_paths(&path).map(|dir| dir.join(adb_name));
    let mut canonical = |path: PathBuf| {
        let path = fs::canonicalize(path).ok()?;
        let metadata = fs::metadata(&path).ok()?;
        if !metadata.is_file() || same_executable(&path, &this) {
            return None;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if metadata.permissions().mode() & 0o111 == 0 {
                return None;
            }
        }
        Some(path)
    };
    match configured {
        Some(path) => canonical(path.into()).ok_or_else(|| {
            "BOX_ADB_ADB_PATH must point to an executable Platform Tools adb, distinct from box-adb".to_owned()
        }),
        None => candidates.find_map(&mut canonical).ok_or_else(|| {
            "Platform Tools adb was not found on PATH. Set BOX_ADB_ADB_PATH to its executable.".to_owned()
        }),
    }
}

/// Compare two paths by identity (device + inode on Unix).
pub fn same_executable(left: &Path, right: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let (Ok(left), Ok(right)) = (fs::metadata(left), fs::metadata(right)) {
            return (left.dev(), left.ino()) == (right.dev(), right.ino());
        }
    }
    left == right
}

/// Make sure the ADB server is reachable, starting the local server when needed.
///
/// With an explicit `ADB_SERVER_SOCKET` (from `-L` or the environment) the configured
/// address is used as-is: if it cannot be reached the command fails instead of
/// talking to the default server, which could restart adbd on the wrong device.
pub(crate) fn ensure_adb_server(client: &AdbClient) -> Result<(), String> {
    if client.probe().is_ok() {
        return Ok(());
    }
    if box_adb::server_socket_is_explicit() {
        let socket = env::var("ADB_SERVER_SOCKET").unwrap_or_default();
        return Err(format!(
            "cannot reach ADB server at {socket:?}; refusing to fall back to the default server \
             (unset ADB_SERVER_SOCKET or fix the -L value)"
        ));
    }
    if !client.addr().ip().is_loopback() {
        return Err(format!(
            "cannot reach ADB server at {}; refusing to start a local server for a remote address",
            client.addr()
        ));
    }
    let adb = platform_adb().map_err(|e| format!("ADB server is not running and {e}"))?;
    let mut command = Command::new(&adb);
    if client.addr().port() != 5037 {
        command.arg("-P").arg(client.addr().port().to_string());
    }
    let status = command
        .arg("start-server")
        .status()
        .map_err(|e| format!("start ADB server with {}: {e}", adb.display()))?;
    if !status.success() {
        return Err(format!(
            "{} start-server exited with {status}",
            adb.display()
        ));
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if client.probe().is_ok() {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(format!(
                "timed out waiting for ADB server at {}",
                client.addr()
            ));
        }
        thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(test)]
mod tests {
    use super::ensure_adb_server;
    use box_adb::AdbClient;
    use std::io::Read;
    use std::net::TcpListener;

    #[test]
    fn probe_connects_to_the_supplied_client_endpoint() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let client = AdbClient::new(listener.local_addr().unwrap()).unwrap();

        ensure_adb_server(&client).unwrap();

        let (mut stream, _) = listener.accept().unwrap();
        stream.set_nonblocking(false).unwrap();
        assert_eq!(stream.read(&mut [0]).unwrap(), 0);
    }
}
