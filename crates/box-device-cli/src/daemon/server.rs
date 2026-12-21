//! Daemon socket server, client handling and process lifecycle.

use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use box_adb::AdbClient;

use crate::daemon::dispatch::dispatch_daemon_args;
use crate::daemon::info::{
    constant_time_eq, daemon_info_path, escape_field, generate_auth_token, read_daemon_info,
    unescape_field, write_daemon_info,
};
use crate::daemon::output::{CmdOutput, write_response};
use crate::daemon::state::DaemonState;

fn handle_client(stream: TcpStream, state: Arc<DaemonState>, token: Arc<String>) {
    let _ = stream.set_nodelay(true);
    let Ok(mut writer) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            continue;
        }
        let mut fields = trimmed.split('\t');
        let Some(got_token) = fields.next() else {
            break;
        };
        if !constant_time_eq(got_token.as_bytes(), token.as_bytes()) {
            let _ = write_response(&mut writer, &CmdOutput::err("unauthorized".to_owned()));
            break;
        }
        let cwd_raw = fields.next().map(unescape_field).unwrap_or_else(|| ".".to_owned());
        let args: Vec<String> = fields.map(unescape_field).collect();
        if args.len() == 1 && args[0] == "__PING__" {
            if write_response(&mut writer, &CmdOutput::ok("PONG\n".to_owned())).is_err() {
                break;
            }
            continue;
        }
        if args.len() == 1 && args[0] == "__STOP__" {
            state.shutdown.store(true, Ordering::Release);
            let _ = write_response(&mut writer, &CmdOutput::ok("STOPPED\n".to_owned()));
            break;
        }
        let resp = dispatch_daemon_args(&state, Path::new(&cwd_raw), &args);
        if write_response(&mut writer, &resp).is_err() {
            break;
        }
    }
}

/// Run the foreground `box-adb daemon` loop on `127.0.0.1:0` and publish `daemon.info`.
pub fn run_daemon() -> Result<(), String> {
    let info_path = daemon_info_path();
    run_daemon_at(&info_path, AdbClient::connect_default().map_err(|e| e.to_string())?)
}

pub fn run_daemon_at(info_path: &Path, adb: AdbClient) -> Result<(), String> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| format!("bind daemon: {e}"))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("daemon local_addr: {e}"))?
        .port();
    let token = Arc::new(generate_auth_token());
    write_daemon_info(info_path, port, &token)?;
    let _ = listener.set_nonblocking(true);

    let state = Arc::new(DaemonState::new(adb));
    while !state.shutdown.load(Ordering::Acquire) {
        match listener.accept() {
            Ok((stream, _)) => {
                let _ = stream.set_nonblocking(false);
                let st = Arc::clone(&state);
                let tok = Arc::clone(&token);
                thread::spawn(move || handle_client(stream, st, tok));
            }
            Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(15));
            }
            Err(_) => break,
        }
    }
    let _ = fs::remove_file(info_path);
    Ok(())
}

pub fn send_daemon_command(
    port: u16,
    token: &str,
    cwd: &str,
    args: &[&str],
) -> Result<(String, String, i32), String> {
    let mut stream = TcpStream::connect_timeout(
        &format!("127.0.0.1:{port}").parse().unwrap(),
        Duration::from_secs(2),
    )
    .map_err(|e| format!("connect daemon: {e}"))?;
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));

    let mut req = format!("{token}\t{}", escape_field(cwd));
    for a in args {
        req.push('\t');
        req.push_str(&escape_field(a));
    }
    req.push('\n');
    stream
        .write_all(req.as_bytes())
        .and_then(|()| stream.flush())
        .map_err(|e| format!("write daemon: {e}"))?;

    let mut reader = BufReader::new(stream);
    let mut stdout = String::new();
    let mut stderr = String::new();
    let mut line = String::new();
    loop {
        line.clear();
        let n = reader.read_line(&mut line).map_err(|e| format!("read daemon: {e}"))?;
        if n == 0 {
            return Err("daemon closed connection unexpectedly".to_owned());
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if let Some(rest) = trimmed.strip_prefix("O:") {
            stdout.push_str(&unescape_field(rest));
            stdout.push('\n');
        } else if let Some(rest) = trimmed.strip_prefix("E:") {
            stderr.push_str(&unescape_field(rest));
            stderr.push('\n');
        } else if let Some(code_str) = trimmed.strip_prefix("X:") {
            let code: i32 = code_str.parse().unwrap_or(1);
            return Ok((stdout, stderr, code));
        }
    }
}

pub fn daemon_status() -> Result<String, String> {
    let path = daemon_info_path();
    let Some((port, token, pid)) = read_daemon_info(&path) else {
        return Ok("box-adb daemon: stopped".to_owned());
    };
    match send_daemon_command(port, &token, ".", &["__PING__"]) {
        Ok((out, _, 0)) if out.trim() == "PONG" => {
            Ok(format!("box-adb daemon: running (port={port}, pid={pid})"))
        }
        _ => {
            let _ = fs::remove_file(&path);
            Ok("box-adb daemon: stopped (cleaned stale daemon.info)".to_owned())
        }
    }
}

pub fn daemon_stop() -> Result<String, String> {
    let path = daemon_info_path();
    let Some((port, token, _pid)) = read_daemon_info(&path) else {
        return Ok("box-adb daemon is not running".to_owned());
    };
    let _ = send_daemon_command(port, &token, ".", &["__STOP__"]);
    let _ = fs::remove_file(&path);
    Ok("Stopped box-adb daemon".to_owned())
}

pub fn daemon_start_detached(exe: &Path) -> Result<String, String> {
    let path = daemon_info_path();
    if let Some((port, token, pid)) = read_daemon_info(&path)
        && let Ok((out, _, 0)) = send_daemon_command(port, &token, ".", &["__PING__"])
        && out.trim() == "PONG"
    {
        return Ok(format!("box-adb daemon already running (port={port}, pid={pid})"));
    }
    Command::new(exe)
        .arg("daemon")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("spawn box-adb daemon: {e}"))?;
    for _ in 0..40 {
        thread::sleep(Duration::from_millis(50));
        if let Some((port, token, pid)) = read_daemon_info(&path)
            && let Ok((out, _, 0)) = send_daemon_command(port, &token, ".", &["__PING__"])
            && out.trim() == "PONG"
        {
            return Ok(format!("Started box-adb daemon (port={port}, pid={pid})"));
        }
    }
    Err("timed out waiting for box-adb daemon to start".to_owned())
}
