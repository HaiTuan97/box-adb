//! Daemon state: warm sessions, device cache and per-device helpers.

use std::collections::{BTreeMap, HashMap};
use std::env;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::thread;
use std::time::Duration;

use box_adb::{AdbClient, DeviceInfo, ForwardLease, resolve_target};
use box_client::RemoteClient;
use box_ui::{Rect, UiNode, dump_ui_via_adb};

pub(crate) struct WarmSession {
    remote: RemoteClient,
    _lease: ForwardLease,
}

pub(crate) struct DaemonState {
    pub(crate) adb: AdbClient,
    devices_cache: Arc<RwLock<Vec<DeviceInfo>>>,
    cache_ready: Arc<AtomicBool>,
    pub(crate) sessions: Mutex<HashMap<String, WarmSession>>,
    pub(crate) shutdown: Arc<AtomicBool>,
}

impl DaemonState {
    pub(crate) fn new(adb: AdbClient) -> Self {
        let devices_cache = Arc::new(RwLock::new(Vec::new()));
        let cache_ready = Arc::new(AtomicBool::new(false));
        let shutdown = Arc::new(AtomicBool::new(false));

        // Seed cache immediately if ADB server is reachable.
        if let Ok(initial) = adb.list_devices()
            && let Ok(mut guard) = devices_cache.write()
        {
            *guard = initial;
            cache_ready.store(true, Ordering::Release);
        }

        // Background push-watcher via `host:track-devices` so `devices` reads straight from RAM (<0.1ms).
        let adb_bg = adb.clone();
        let cache_bg = Arc::clone(&devices_cache);
        let ready_bg = Arc::clone(&cache_ready);
        let stop_bg = Arc::clone(&shutdown);
        thread::spawn(move || {
            while !stop_bg.load(Ordering::Relaxed) {
                match adb_bg.watch_devices() {
                    Ok((rx, handle)) => {
                        while !stop_bg.load(Ordering::Relaxed) {
                            match rx.recv_timeout(Duration::from_millis(250)) {
                                Ok(list) => {
                                    if let Ok(mut guard) = cache_bg.write() {
                                        *guard = list;
                                        ready_bg.store(true, Ordering::Release);
                                    }
                                }
                                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                            }
                        }
                        drop(handle);
                    }
                    Err(_) => {
                        thread::sleep(Duration::from_millis(500));
                    }
                }
            }
        });

        Self {
            adb,
            devices_cache,
            cache_ready,
            sessions: Mutex::new(HashMap::new()),
            shutdown,
        }
    }

    pub(crate) fn current_devices(&self) -> Result<Vec<DeviceInfo>, String> {
        if self.cache_ready.load(Ordering::Acquire)
            && let Ok(guard) = self.devices_cache.read()
        {
            return Ok(guard.clone());
        }
        let list = self.adb.list_devices().map_err(|e| e.to_string())?;
        if let Ok(mut guard) = self.devices_cache.write() {
            *guard = list.clone();
            self.cache_ready.store(true, Ordering::Release);
        }
        Ok(list)
    }

    pub(crate) fn pick_serial(
        &self,
        explicit: Option<&str>,
        aliases: &BTreeMap<String, String>,
    ) -> Result<String, String> {
        let devices = self.current_devices()?;
        let env_serial = env::var("ANDROID_SERIAL").ok().filter(|s| !s.is_empty());
        let target = explicit.or(env_serial.as_deref());
        resolve_target(&devices, aliases, target).map_err(|e| e.to_string())
    }

    pub(crate) fn with_warm_remote<T, F>(&self, serial: &str, mut f: F) -> Result<T, String>
    where
        F: FnMut(&mut RemoteClient) -> Result<T, String>,
    {
        let mut sessions = self.sessions.lock().map_err(|_| "session lock poisoned".to_owned())?;
        if let Some(sess) = sessions.get_mut(serial) {
            match f(&mut sess.remote) {
                Ok(val) => return Ok(val),
                Err(_) => {
                    sessions.remove(serial);
                }
            }
        }
        let (remote, lease) = crate::connect_remote(&self.adb, serial)?;
        sessions.insert(
            serial.to_owned(),
            WarmSession {
                remote,
                _lease: lease,
            },
        );
        let sess = sessions.get_mut(serial).unwrap();
        let res = f(&mut sess.remote);
        if res.is_err() {
            sessions.remove(serial);
        }
        res
    }

    pub(crate) fn fast_ui_nodes(&self, serial: &str) -> Result<Vec<UiNode>, String> {
        if let Ok(nodes) = self.with_warm_remote(serial, |remote| {
            let bin = remote
                .get_ui_snapshot(false)
                .map(|snap| snap.nodes)
                .or_else(|_| remote.get_ui_tree_bin())
                .map_err(|e| format!("{e:?}"))?;
            Ok(bin
                .into_iter()
                .map(|n| UiNode {
                    resource_id: n.id,
                    text: n.text,
                    content_desc: n.desc,
                    class_name: String::new(),
                    clickable: n.clickable,
                    enabled: true,
                    bounds: Some(Rect {
                        left: n.bounds[0],
                        top: n.bounds[1],
                        right: n.bounds[2],
                        bottom: n.bounds[3],
                    }),
                })
                .collect::<Vec<_>>())
        }) {
            return Ok(nodes);
        }
        dump_ui_via_adb(&self.adb, serial).map_err(|e| e.to_string())
    }
}
