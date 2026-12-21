//! Device list watcher subscription.

use std::io;
use std::net::{Shutdown, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::Duration;

use crate::client::AdbClient;
use crate::device::{DeviceInfo, parse_devices_l};
use crate::error::AdbError;
use crate::transport::read_len_string;

pub struct DeviceWatcherHandle {
    stopped: Arc<AtomicBool>,
    stream: TcpStream,
    join: Option<thread::JoinHandle<()>>,
}

impl DeviceWatcherHandle {
    pub fn cancel(&mut self) {
        self.stopped.store(true, Ordering::Release);
        let _ = self.stream.shutdown(Shutdown::Both);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

impl Drop for DeviceWatcherHandle {
    fn drop(&mut self) {
        self.cancel();
    }
}

impl AdbClient {
    /// Watch device list changes (`host:track-devices-l`) with a cancellable subscription handle.
    pub fn watch_devices(&self) -> Result<(mpsc::Receiver<Vec<DeviceInfo>>, DeviceWatcherHandle), AdbError> {
        let mut stream = self.open_stream()?;
        Self::send_cmd(&mut stream, "host:track-devices-l")?;
        stream.set_read_timeout(Some(Duration::from_millis(250)))?;
        let stopper = stream.try_clone()?;
        let stopped = Arc::new(AtomicBool::new(false));
        let stopped_bg = Arc::clone(&stopped);
        let (tx, rx) = mpsc::channel();
        let join = thread::spawn(move || {
            while !stopped_bg.load(Ordering::Acquire) {
                match read_len_string(&mut stream) {
                    Ok(raw) => {
                        if tx.send(parse_devices_l(&raw)).is_err() {
                            break;
                        }
                    }
                    Err(AdbError::Io(ref e))
                        if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) =>
                    {
                        continue;
                    }
                    Err(_) => break,
                }
            }
        });
        Ok((
            rx,
            DeviceWatcherHandle {
                stopped,
                stream: stopper,
                join: Some(join),
            },
        ))
    }
}
