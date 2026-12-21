//! Bounded, cancellable logcat streaming.

use std::collections::VecDeque;
use std::io::{self, BufRead, BufReader};
use std::net::{Shutdown, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::client::AdbClient;
use crate::error::AdbError;

pub(crate) fn sanitize_logcat_filter(filter: &str) -> Result<String, AdbError> {
    let trimmed = filter.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    let tokens: Vec<&str> = trimmed.split_whitespace().collect();
    for tok in &tokens {
        if tok.starts_with('-') {
            return Err(AdbError::BadStatus(format!(
                "logcat flags are not allowed in filter: {tok}"
            )));
        }
        let valid = tok.bytes().all(|b| {
            b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b':' | b'*' | b'/')
        });
        if !valid {
            return Err(AdbError::BadStatus(format!(
                "unsafe characters in logcat filter: {tok}"
            )));
        }
    }
    Ok(tokens.join(" "))
}

pub struct LogcatStream {
    queue: Arc<(Mutex<VecDeque<String>>, Condvar)>,
    dropped: Arc<AtomicUsize>,
    stopped: Arc<AtomicBool>,
    stream: TcpStream,
    join: Option<thread::JoinHandle<()>>,
}

impl LogcatStream {
    pub fn dropped_count(&self) -> usize {
        self.dropped.load(Ordering::Relaxed)
    }

    pub fn recv_timeout(&self, timeout: Duration) -> Option<String> {
        let deadline = Instant::now() + timeout;
        let (lock, cv) = &*self.queue;
        let mut q = lock.lock().ok()?;
        while q.is_empty() && !self.stopped.load(Ordering::Acquire) {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                break;
            }
            let (guard, wait_res) = cv.wait_timeout(q, remaining).ok()?;
            q = guard;
            if wait_res.timed_out() {
                break;
            }
        }
        q.pop_front()
    }

    pub fn stop(&mut self) {
        self.stopped.store(true, Ordering::Release);
        let _ = self.stream.shutdown(Shutdown::Both);
        self.queue.1.notify_all();
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

impl Drop for LogcatStream {
    fn drop(&mut self) {
        self.stop();
    }
}

impl AdbClient {
    /// Open a bounded, cancellable `logcat` stream on `serial`.
    pub fn stream_logcat(
        &self,
        serial: &str,
        filter_spec: Option<&str>,
        max_queue: usize,
    ) -> Result<LogcatStream, AdbError> {
        let mut stream = self.open_transport(serial)?;
        let cmd = match filter_spec {
            Some(f) if !f.trim().is_empty() => {
                let sanitized = sanitize_logcat_filter(f)?;
                format!("exec:logcat -v time {sanitized}")
            }
            _ => "exec:logcat -v time".to_owned(),
        };
        Self::send_cmd(&mut stream, &cmd)?;
        stream.set_read_timeout(Some(Duration::from_millis(250)))?;
        let stopper = stream.try_clone()?;
        let stopped = Arc::new(AtomicBool::new(false));
        let stopped_bg = Arc::clone(&stopped);
        let cap = max_queue.max(1);
        let queue = Arc::new((Mutex::new(VecDeque::with_capacity(cap)), Condvar::new()));
        let queue_bg = Arc::clone(&queue);
        let dropped = Arc::new(AtomicUsize::new(0));
        let dropped_bg = Arc::clone(&dropped);

        let join = thread::spawn(move || {
            let mut reader = BufReader::new(stream);
            let mut raw = Vec::with_capacity(512);
            while !stopped_bg.load(Ordering::Acquire) {
                raw.clear();
                match reader.read_until(b'\n', &mut raw) {
                    Ok(0) => break,
                    Err(ref e)
                        if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) =>
                    {
                        continue;
                    }
                    Err(_) => break,
                    Ok(_) => {
                        if raw.len() > 64 * 1024 {
                            raw.truncate(64 * 1024);
                        }
                        let text = String::from_utf8_lossy(&raw);
                        let (lock, cv) = &*queue_bg;
                        if let Ok(mut q) = lock.lock() {
                            if q.len() >= cap {
                                q.pop_front();
                                dropped_bg.fetch_add(1, Ordering::Relaxed);
                            }
                            q.push_back(text.trim_end_matches(['\r', '\n']).to_owned());
                            cv.notify_one();
                        }
                    }
                }
            }
            stopped_bg.store(true, Ordering::Release);
            queue_bg.1.notify_all();
        });

        Ok(LogcatStream {
            queue,
            dropped,
            stopped,
            stream: stopper,
            join: Some(join),
        })
    }

    /// Fetch the most recent `max_lines` from `logcat` (`logcat -v time -t <max_lines>`).
    pub fn recent_logcat(
        &self,
        serial: &str,
        filter_spec: Option<&str>,
        max_lines: usize,
    ) -> Result<Vec<String>, AdbError> {
        let count = max_lines.clamp(1, 5000);
        let cmd = match filter_spec {
            Some(f) if !f.trim().is_empty() => {
                let sanitized = sanitize_logcat_filter(f)?;
                format!("logcat -v time -t {count} {sanitized}")
            }
            _ => format!("logcat -v time -t {count}"),
        };
        let bytes = self.exec_out(serial, &cmd)?;
        let text = String::from_utf8_lossy(&bytes);
        Ok(text.lines().map(str::to_owned).collect())
    }
}
