//! Control-socket bridge to the legacy Java shim (feature `legacy-shim`).

use std::thread;
use std::time::Duration;

use box_adb::{AdbClient, ForwardLease};

use crate::RemoteClient;

/// A live control connection to the legacy shim, owning its host port forward.
pub struct ShimSession {
    /// Connected control client.
    pub client: RemoteClient,
    /// Forward lease; dropping it removes the host-side mapping.
    pub lease: ForwardLease,
}

/// Connect to the legacy shim on `serial`, launching it when it is not running.
pub fn connect_shim(adb: &AdbClient, serial: &str, max_size: u16) -> Result<ShimSession, String> {
    let lease = adb
        .acquire_fresh_forward(serial, "localabstract:pixel5_remote_ctrl")
        .map_err(|e| e.to_string())?;
    if let Some(client) = ping_shim(lease.port) {
        return Ok(ShimSession { client, lease });
    }
    let adb_bg = adb.clone();
    let serial_bg = serial.to_owned();
    thread::spawn(move || {
        let _ = adb_bg.shell_long_lived(
            &serial_bg,
            &format!(
                "CLASSPATH=/data/local/tmp/classes.dex app_process / com.bizbox.boxagent.Server /data/local/tmp/libbox_agent.so pixel5_remote_ctrl '' '' {max_size}"
            ),
        );
    });
    for _ in 0..35 {
        if let Some(client) = ping_shim(lease.port) {
            return Ok(ShimSession { client, lease });
        }
        thread::sleep(Duration::from_millis(120));
    }
    Err("timed out waiting for legacy shim control socket".to_owned())
}

fn ping_shim(port: u16) -> Option<RemoteClient> {
    let mut client = RemoteClient::connect(("127.0.0.1", port)).ok()?;
    (client.ping(1).ok() == Some(1)).then_some(client)
}

#[cfg(test)]
mod tests {
    use std::io::{self, Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::thread;
    use std::time::{Duration, Instant};

    use box_proto::ControlMsg;

    use super::*;

    fn read_adb_req(stream: &mut TcpStream) -> String {
        let mut hdr = [0u8; 4];
        stream.read_exact(&mut hdr).unwrap();
        let len = box_adb::parse_hex_len(hdr).unwrap();
        let mut buf = vec![0u8; len];
        stream.read_exact(&mut buf).unwrap();
        String::from_utf8(buf).unwrap()
    }

    fn read_frame(stream: &mut TcpStream) -> ControlMsg {
        let mut hdr = [0u8; 8];
        stream.read_exact(&mut hdr).unwrap();
        let len = u32::from_be_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
        let mut full = vec![0u8; 8 + len];
        full[0..8].copy_from_slice(&hdr);
        stream.read_exact(&mut full[8..]).unwrap();
        ControlMsg::decode_frame(&full).unwrap()
    }

    fn forward_reply(stream: &mut TcpStream, shim_port: u16) {
        assert_eq!(
            read_adb_req(stream),
            "host-serial:SER:forward:norebind:tcp:0;localabstract:pixel5_remote_ctrl"
        );
        stream.write_all(b"OKAY").unwrap();
        stream.write_all(b"OKAY").unwrap();
        let port = shim_port.to_string();
        stream
            .write_all(format!("{:04X}{port}", port.len()).as_bytes())
            .unwrap();
    }

    #[test]
    fn connect_shim_reuses_a_running_shim_without_spawning() {
        let shim = TcpListener::bind("127.0.0.1:0").unwrap();
        let shim_port = shim.local_addr().unwrap().port();
        let shim_thread = thread::spawn(move || {
            let (mut sock, _) = shim.accept().unwrap();
            assert_eq!(read_frame(&mut sock), ControlMsg::Ping(1));
            sock.write_all(&ControlMsg::Pong(1).encode_frame().unwrap())
                .unwrap();
        });

        let adb_srv = TcpListener::bind("127.0.0.1:0").unwrap();
        let adb_addr = adb_srv.local_addr().unwrap();
        let adb_thread = thread::spawn(move || {
            let (mut s, _) = adb_srv.accept().unwrap();
            forward_reply(&mut s, shim_port);
            adb_srv.set_nonblocking(true).unwrap();
            let deadline = Instant::now() + Duration::from_millis(400);
            while Instant::now() < deadline {
                match adb_srv.accept() {
                    Ok(_) => panic!("unexpected exec connection when the shim is already running"),
                    Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(20))
                    }
                    Err(_) => break,
                }
            }
        });

        let adb = AdbClient::new(adb_addr).unwrap();
        let mut session = connect_shim(&adb, "SER", 1280).unwrap();
        assert_eq!(session.client.ping(2).unwrap_or(0), 0); // shim mock answered only ping(1)
        adb_thread.join().unwrap();
        shim_thread.join().unwrap();
    }

    #[test]
    fn connect_shim_launches_the_java_shim_when_not_running() {
        let shim = TcpListener::bind("127.0.0.1:0").unwrap();
        let shim_port = shim.local_addr().unwrap().port();
        let shim_thread = thread::spawn(move || {
            // first connection: silent close (shim not up yet)
            let (first, _) = shim.accept().unwrap();
            drop(first);
            // second connection: answer the ping
            let (mut sock, _) = shim.accept().unwrap();
            assert_eq!(read_frame(&mut sock), ControlMsg::Ping(1));
            sock.write_all(&ControlMsg::Pong(1).encode_frame().unwrap())
                .unwrap();
        });

        let adb_srv = TcpListener::bind("127.0.0.1:0").unwrap();
        let adb_addr = adb_srv.local_addr().unwrap();
        let adb_thread = thread::spawn(move || {
            let (mut s, _) = adb_srv.accept().unwrap();
            forward_reply(&mut s, shim_port);
            let (mut t, _) = adb_srv.accept().unwrap();
            assert_eq!(read_adb_req(&mut t), "host:transport:SER");
            t.write_all(b"OKAY").unwrap();
            let exec = read_adb_req(&mut t);
            assert!(
                exec.starts_with("exec:CLASSPATH=/data/local/tmp/classes.dex app_process / com.bizbox.boxagent.Server"),
                "unexpected exec: {exec}"
            );
            assert!(exec.contains("pixel5_remote_ctrl"));
            t.write_all(b"OKAY").unwrap();
        });

        let adb = AdbClient::new(adb_addr).unwrap();
        let session = connect_shim(&adb, "SER", 1280).unwrap();
        assert_eq!(session.lease.port, shim_port);
        adb_thread.join().unwrap();
        shim_thread.join().unwrap();
    }
}
