//! Cached remote sessions and the per-device session pool.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use box_adb::{AdbClient, DEFAULT_ADB_ADDR, ForwardLease, default_alias_path, load_aliases_checked, resolve_target};
use box_client::RemoteClient;

use crate::agent::{allocate_forward_port, find_agent_artifact, push_if_needed};

pub(crate) struct CachedSession {
    pub(crate) port: u16,
    pub(crate) owned_forward: bool,
    client: RemoteClient,
    _lease: Option<ForwardLease>,
}

#[derive(Default)]
pub struct RemoteSessionPool {
    pub(crate) sessions: BTreeMap<String, CachedSession>,
}

pub(crate) static REMOTE_POOL: Mutex<Option<RemoteSessionPool>> = Mutex::new(None);

pub(crate) fn pick_serial(client: &AdbClient, explicit: Option<&str>) -> Result<String, String> {
    let devices = client.list_devices().map_err(|e| e.to_string())?;
    let aliases = load_aliases_checked(&default_alias_path()).map_err(|e| e.to_string())?;
    resolve_target(&devices, &aliases, explicit).map_err(|e| e.to_string())
}

impl RemoteSessionPool {
    fn ensure_connected(&mut self, adb_addr: &str, serial_opt: Option<&str>) -> Result<String, String> {
        let adb = AdbClient::new(adb_addr).map_err(|e| e.to_string())?;
        let devices = adb.list_devices().map_err(|e| e.to_string())?;
        let aliases = load_aliases_checked(&default_alias_path()).map_err(|e| e.to_string())?;
        let serial = resolve_target(&devices, &aliases, serial_opt).map_err(|e| e.to_string())?;

        if let Some(agent) = box_client::agent::embedded() {
            let (client, lease) = agent.connect_control(&adb, &serial)?;
            self.sessions.insert(serial.clone(), CachedSession {
                port: lease.port,
                owned_forward: false,
                client,
                _lease: Some(lease),
            });
            return Ok(serial);
        }

        let forwards = adb.list_forwards().unwrap_or_default();
        if let Some(existing) = forwards
            .iter()
            .find(|f| f.serial == serial && f.remote == "localabstract:pixel5_remote_ctrl")
            && let Some(port_str) = existing.local.strip_prefix("tcp:")
            && let Ok(port) = port_str.parse::<u16>()
            && let Ok(mut c) = RemoteClient::connect(("127.0.0.1", port))
            && c.ping(1).is_ok()
        {
            self.sessions.insert(
                serial.clone(),
                CachedSession {
                    port,
                    owned_forward: false,
                    client: c,
                    _lease: None,
                },
            );
            return Ok(serial);
        }

        let port = allocate_forward_port(&forwards)?;
        let local_spec = format!("tcp:{port}");
        adb.forward(&serial, &local_spec, "localabstract:pixel5_remote_ctrl")
            .map_err(|e| e.to_string())?;

        if let Ok(mut c) = RemoteClient::connect(("127.0.0.1", port))
            && c.ping(1).is_ok()
        {
            self.sessions.insert(
                serial.clone(),
                CachedSession {
                    port,
                    owned_forward: true,
                    client: c,
                    _lease: None,
                },
            );
            return Ok(serial);
        }

        let dex_path = find_agent_artifact("target/android-shim/classes.dex", "classes.dex")
            .ok_or("classes.dex not found")?;
        let so_path = find_agent_artifact(
            "target/aarch64-linux-android/release/libbox_agent.so",
            "libbox_agent.so",
        )
        .ok_or("libbox_agent.so not found")?;

        push_if_needed(&adb, &serial, &dex_path, "/data/local/tmp/classes.dex", 0o644)?;
        push_if_needed(&adb, &serial, &so_path, "/data/local/tmp/libbox_agent.so", 0o755)?;

        let server_running = adb
            .shell(&serial, "pgrep -f '[c]om.bizbox.boxagent.Server' || true")
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        if !server_running {
            let adb_bg = adb.clone();
            let serial_bg = serial.clone();
            thread::spawn(move || {
                let _ = adb_bg.shell_long_lived(
                    &serial_bg,
                    "CLASSPATH=/data/local/tmp/classes.dex app_process / com.bizbox.boxagent.Server /data/local/tmp/libbox_agent.so pixel5_remote_ctrl '' '' 1280",
                );
            });
        }

        for _ in 0..35 {
            if let Ok(mut c) = RemoteClient::connect(("127.0.0.1", port))
                && c.ping(1).is_ok()
            {
                self.sessions.insert(
                    serial.clone(),
                    CachedSession {
                        port,
                        owned_forward: true,
                        client: c,
                        _lease: None,
                    },
                );
                return Ok(serial);
            }
            thread::sleep(Duration::from_millis(120));
        }
        let _ = adb.kill_forward(&serial, &local_spec);
        Err(format!("timed out starting box-agent on {serial}"))
    }

    pub fn with_remote<T>(
        &mut self,
        adb_addr: &str,
        serial_opt: Option<&str>,
        f: impl Fn(&mut RemoteClient) -> Result<T, String>,
    ) -> Result<(String, T), String> {
        let candidate_key: Option<String> = match serial_opt {
            Some(s) if self.sessions.contains_key(s) => Some(s.to_owned()),
            Some(alias) => load_aliases_checked(&default_alias_path())
                .ok()
                .and_then(|map| map.get(alias).cloned())
                .filter(|resolved| self.sessions.contains_key(resolved)),
            None if self.sessions.len() == 1 => self.sessions.keys().next().cloned(),
            None => None,
        };
        if let Some(s) = candidate_key
            && let Some(sess) = self.sessions.get_mut(&s)
        {
            match f(&mut sess.client) {
                Ok(v) => return Ok((s, v)),
                Err(_) => {
                    if let Some(old) = self.sessions.remove(&s)
                        && old.owned_forward
                        && let Ok(adb) = AdbClient::new(adb_addr)
                    {
                        let _ = adb.kill_forward(&s, &format!("tcp:{}", old.port));
                    }
                }
            }
        }
        let serial = self.ensure_connected(adb_addr, serial_opt)?;
        let sess = self
            .sessions
            .get_mut(&serial)
            .ok_or_else(|| format!("missing cached session for {serial}"))?;
        let val = f(&mut sess.client)?;
        Ok((serial, val))
    }
}

pub(crate) fn with_cached_remote<T>(
    serial_opt: Option<&str>,
    f: impl Fn(&mut RemoteClient) -> Result<T, String>,
) -> Result<T, String> {
    with_cached_remote_with_serial(serial_opt, f).map(|(_, v)| v)
}

pub(crate) fn with_cached_remote_with_serial<T>(
    serial_opt: Option<&str>,
    f: impl Fn(&mut RemoteClient) -> Result<T, String>,
) -> Result<(String, T), String> {
    if std::env::var_os("BOX_REMOTE_ADB_ONLY").is_some() {
        return Err("ADB-only session".into());
    }
    let mut guard = REMOTE_POOL.lock().map_err(|_| "lock poisoned".to_owned())?;
    let pool = guard.get_or_insert_with(RemoteSessionPool::default);
    pool.with_remote(DEFAULT_ADB_ADDR, serial_opt, f)
}

/// Fall back only if an agent was unavailable before the operation started.
pub(crate) fn with_agent_action<T>(
    serial: &str,
    f: impl FnOnce(&mut RemoteClient) -> Result<T, box_client::RemoteError>,
) -> Result<Option<T>, String> {
    if std::env::var_os("BOX_REMOTE_ADB_ONLY").is_some() {
        return Ok(None);
    }
    let mut guard = REMOTE_POOL.lock().map_err(|_| "lock poisoned")?;
    let pool = guard.get_or_insert_with(RemoteSessionPool::default);
    if let Some(session) = pool.sessions.get_mut(serial)
        && session.client.ping(1).is_ok()
    {
        return f(&mut session.client).map(Some).map_err(|e| format!("{e:?}"));
    }
    if let Some(old) = pool.sessions.remove(serial)
        && old.owned_forward
        && let Ok(adb) = AdbClient::connect_default()
    {
        let _ = adb.kill_forward(serial, &format!("tcp:{}", old.port));
    }
    if pool.ensure_connected(DEFAULT_ADB_ADDR, Some(serial)).is_err() {
        return Ok(None);
    }
    let session = pool.sessions.get_mut(serial).ok_or("missing agent session")?;
    f(&mut session.client).map(Some).map_err(|e| format!("{e:?}"))
}
