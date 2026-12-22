//! Deployment for the Android payload bundled into a release executable.

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use box_adb::{AdbClient, ForwardLease};

use crate::RemoteClient;

pub struct AgentBundle {
    pub id: &'static str,
    dex: &'static [u8],
    native: &'static [u8],
}

#[cfg(box_embedded_agent)]
static EMBEDDED: AgentBundle = AgentBundle {
    id: env!("BOX_ADB_EMBEDDED_ID"),
    dex: include_bytes!(concat!(env!("OUT_DIR"), "/classes.dex")),
    native: include_bytes!(concat!(env!("OUT_DIR"), "/libbox_agent.so")),
};

pub fn embedded() -> Option<&'static AgentBundle> {
    #[cfg(box_embedded_agent)]
    return Some(&EMBEDDED);
    #[cfg(not(box_embedded_agent))]
    return None;
}

fn next_suffix() -> String {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
    format!("{:x}_{nanos:x}_{sequence:x}", std::process::id())
}

impl AgentBundle {
    fn control_socket(&self) -> String {
        format!("box_adb_{}_ctrl", self.id)
    }

    fn deploy(&self, adb: &AdbClient, serial: &str) -> Result<(String, String), String> {
        let prefix = format!("/data/local/tmp/box-adb-{}", self.id);
        let dex = format!("{prefix}.dex");
        let native = format!("{prefix}.so");
        Self::install_file(adb, serial, &dex, self.dex, 0o644)?;
        Self::install_file(adb, serial, &native, self.native, 0o755)?;
        Ok((dex, native))
    }

    fn install_file(
        adb: &AdbClient,
        serial: &str,
        path: &str,
        data: &[u8],
        mode: u32,
    ) -> Result<(), String> {
        if let Ok(Some((actual_mode, size, _))) = adb.sync_stat(serial, path)
            && actual_mode & 0o777 == mode
            && size as usize == data.len()
            && let Ok(existing) = adb.sync_recv(serial, path)
            && existing == data
        {
            return Ok(());
        }
        let temporary = format!("{path}.{}", next_suffix());
        let uploaded = adb
            .sync_send(serial, &temporary, mode, 1_700_000_000, data)
            .map_err(|error| error.to_string());
        let result = uploaded.and_then(|()| {
            checked_shell(
                adb,
                serial,
                &format!("chmod {mode:o} '{temporary}' && mv -f '{temporary}' '{path}'"),
            )
            .map(|_| ())
        });
        if result.is_err() {
            let _ = adb.shell(serial, &format!("rm -f '{temporary}'"));
        }
        result.map_err(|error| format!("install embedded agent {path}: {error}"))
    }

    pub fn connect_control(
        &self,
        adb: &AdbClient,
        serial: &str,
    ) -> Result<(RemoteClient, ForwardLease), String> {
        let socket = self.control_socket();
        let lease = forward(adb, serial, &socket)?;
        if let Some(client) = ping(lease.addr()) {
            return Ok((client, lease));
        }
        let (dex, native) = self.deploy(adb, serial)?;
        launch(adb, serial, &dex, &native, [&socket, "", ""], 1280)?;
        wait_for_control_at(lease.addr()).map(|client| (client, lease))
    }

    /// Hand off Android's single UiAutomation session on an explicitly selected device.
    pub fn upgrade_control(&self, adb: &AdbClient, serial: &str) -> Result<(), String> {
        let current = self.control_socket();
        let sockets = control_processes(&checked_shell(adb, serial, "ps -A -o ARGS")?)?;
        let previous: Vec<_> = sockets
            .iter()
            .filter(|socket| **socket != current)
            .collect();

        if !previous.is_empty() {
            // A new daemon launched before the handoff must reconnect UiAutomation as well.
            for socket in previous
                .into_iter()
                .chain(sockets.iter().filter(|s| **s == current))
            {
                stop_control(adb, serial, socket)?;
            }
        }
        self.connect_control(adb, serial).map(|_| ())
    }

    pub fn start_mirror(
        &self,
        adb: &AdbClient,
        serial: &str,
        audio: bool,
        max_size: u32,
    ) -> Result<MirrorSession, String> {
        let prefix = format!("box_adb_m_{}", next_suffix());
        let control = format!("{prefix}_c");
        let video = format!("{prefix}_v");
        let audio_name = if audio {
            format!("{prefix}_a")
        } else {
            String::new()
        };
        let control_forward = forward(adb, serial, &control)?;
        let video_forward = forward(adb, serial, &video)?;
        let audio_forward = if audio {
            Some(forward(adb, serial, &audio_name)?)
        } else {
            None
        };
        let (dex, native) = self.deploy(adb, serial)?;
        let pid = launch(
            adb,
            serial,
            &dex,
            &native,
            [&control, &video, &audio_name],
            max_size,
        )?;
        Ok(MirrorSession {
            adb: adb.clone(),
            serial: serial.to_owned(),
            control,
            pid,
            control_forward,
            video_forward,
            audio_forward,
        })
    }
}

fn control_processes(output: &str) -> Result<Vec<String>, String> {
    let mut sockets = Vec::new();
    for line in output.lines() {
        let mut args = line.split_whitespace();
        let Some("com.pixel5remote.Server" | "com.bizbox.boxagent.Server") = args.find(|arg| {
            matches!(
                *arg,
                "com.pixel5remote.Server" | "com.bizbox.boxagent.Server"
            )
        }) else {
            continue;
        };
        let (Some(native), Some(control)) = (args.next(), args.next()) else {
            continue;
        };
        if native == "/data/local/tmp/libbox_agent.so" && control == "pixel5_remote_ctrl" {
            if args.any(|arg| arg == "pixel5_remote_vid") {
                return Err(
                    "close the legacy mirror on this device before upgrading the agent".to_owned(),
                );
            }
        } else {
            let Some(id) = control
                .strip_prefix("box_adb_")
                .and_then(|name| name.strip_suffix("_ctrl"))
            else {
                continue;
            };
            if id.len() != 24
                || !id.bytes().all(|b| b.is_ascii_hexdigit())
                || native != format!("/data/local/tmp/box-adb-{id}.so")
            {
                continue;
            }
        }
        let control = control.to_owned();
        if !sockets.contains(&control) {
            sockets.push(control);
        }
    }
    Ok(sockets)
}

fn stop_control(adb: &AdbClient, serial: &str, socket: &str) -> Result<(), String> {
    let lease = forward(adb, serial, socket)?;
    // The app_process main thread can exit before the shutdown reply is written.
    let shutdown = wait_for_control_at(lease.addr()).and_then(|mut client| {
        client
            .shutdown()
            .map_err(|error| format!("stop previous agent {socket}: {error:?}"))
    });
    for _ in 0..40 {
        if !control_processes(&checked_shell(adb, serial, "ps -A -o ARGS")?)?
            .iter()
            .any(|running| running == socket)
        {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(120));
    }
    Err(shutdown
        .err()
        .unwrap_or_else(|| format!("previous agent {socket} did not exit on {serial}")))
}

pub struct MirrorSession {
    adb: AdbClient,
    serial: String,
    control: String,
    pid: u32,
    pub control_forward: ForwardLease,
    pub video_forward: ForwardLease,
    pub audio_forward: Option<ForwardLease>,
}

impl Drop for MirrorSession {
    fn drop(&mut self) {
        let pid = self.pid;
        let control = &self.control;
        // The unique socket argument identifies our process even if Android recycles the PID.
        let _ = self.adb.shell(&self.serial, &format!(
            "if tr '\\000' '\\n' < /proc/{pid}/cmdline 2>/dev/null | grep -Fxq '{control}'; then kill {pid}; fi"
        ));
    }
}

fn checked_shell(adb: &AdbClient, serial: &str, cmd: &str) -> Result<String, String> {
    let result = adb
        .shell_v2(serial, cmd)
        .map_err(|error| error.to_string())?;
    match result.exit_code {
        Some(0) => Ok(result.stdout_lossy()),
        status => Err(format!(
            "agent command returned {status:?}: {}",
            result.stderr_lossy().trim()
        )),
    }
}

fn forward(adb: &AdbClient, serial: &str, socket: &str) -> Result<ForwardLease, String> {
    adb.acquire_fresh_forward(serial, &format!("localabstract:{socket}"))
        .map_err(|error| format!("forward agent socket {socket}: {error}"))
}

fn launch(
    adb: &AdbClient,
    serial: &str,
    dex: &str,
    native: &str,
    [control, video, audio]: [&str; 3],
    max_size: u32,
) -> Result<u32, String> {
    let output = checked_shell(
        adb,
        serial,
        &format!(
            "CLASSPATH='{dex}' nohup app_process / com.bizbox.boxagent.Server '{native}' '{control}' '{video}' '{audio}' {max_size} </dev/null >/dev/null 2>&1 & echo $!"
        ),
    )?;
    output
        .trim()
        .parse()
        .map_err(|_| "agent startup did not return a PID".to_owned())
}

fn ping(addr: SocketAddr) -> Option<RemoteClient> {
    let mut client = RemoteClient::connect(addr).ok()?;
    (client.ping(1).ok() == Some(1)).then_some(client)
}

pub fn wait_for_control(port: u16) -> Result<RemoteClient, String> {
    wait_for_control_at(SocketAddr::from((Ipv4Addr::LOCALHOST, port)))
}

fn wait_for_control_at(addr: SocketAddr) -> Result<RemoteClient, String> {
    for _ in 0..40 {
        if let Some(client) = ping(addr) {
            return Ok(client);
        }
        thread::sleep(Duration::from_millis(120));
    }
    Err("timed out waiting for the embedded box-adb agent".to_owned())
}

#[cfg(test)]
mod tests {
    use super::control_processes;

    #[test]
    fn upgrade_recognizes_box_control_agents_and_leaves_other_processes_alone() {
        let processes = "+app_process / com.pixel5remote.Server /data/local/tmp/libbox_agent.so pixel5_remote_ctrl 1280\n\
app_process / com.bizbox.boxagent.Server /data/local/tmp/box-adb-0123456789abcdef01234567.so box_adb_0123456789abcdef01234567_ctrl 1280\n\
app_process / com.bizbox.boxagent.Server /data/local/tmp/other.so box_adb_0123456789abcdef01234567_ctrl 1280\n\
app_process / unrelated.Server /data/local/tmp/libbox_agent.so other_ctrl 1280\n";
        assert_eq!(
            control_processes(processes).unwrap(),
            [
                "pixel5_remote_ctrl",
                "box_adb_0123456789abcdef01234567_ctrl"
            ]
        );
        let mirror = "app_process / com.pixel5remote.Server /data/local/tmp/libbox_agent.so pixel5_remote_ctrl pixel5_remote_vid 1280";
        assert!(control_processes(mirror).is_err());
    }
}
