//! `box-adb device` CLI command handlers (device).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use box_adb::{AdbClient, Transport};

use crate::target::{parse_wlan_ip, pick_serial};

pub(crate) fn run(
    client: &AdbClient,
    args: &[String],
    global_target: Option<&str>,
    aliases: &BTreeMap<String, String>,
    prog: &str,
    transport: Transport,
) -> Result<(), String> {
    let cmd = args.first().map(String::as_str).unwrap_or("help");
    match cmd {
        "devices" => {
            let devices = if transport == Transport::Native {
                client.list_devices().map_err(|e| e.to_string())?
            } else {
                transport.devices().map_err(|e| e.to_string())?
            };
            for d in devices {
                let alias = aliases
                    .iter()
                    .find(|(_, v)| *v == &d.serial)
                    .map(|(k, _)| k.as_str())
                    .unwrap_or("-");
                println!(
                    "{}\t{}\t{:?}\tmodel={}\tdevice={}",
                    alias,
                    d.serial,
                    d.state,
                    d.model.as_deref().unwrap_or("-"),
                    d.device.as_deref().unwrap_or("-")
                );
            }
        }
        "pair" => {
            let addr = args.get(1).ok_or_else(|| format!("usage: {prog} pair <ip:port> <code>"))?;
            let code = args.get(2).ok_or_else(|| format!("usage: {prog} pair <ip:port> <code>"))?;
            println!("{}", client.pair(addr, code).map_err(|e| e.to_string())?);
        }
        "connect" => {
            let addr = args.get(1).ok_or_else(|| format!("usage: {prog} connect <ip:port>"))?;
            println!("{}", client.connect_wireless(addr).map_err(|e| e.to_string())?);
        }
        "status" => {
            let serial = pick_serial(client, args.get(1).map(String::as_str).or(global_target), aliases)?;
            let model = client.shell(&serial, "getprop ro.product.model").map_err(|e| e.to_string())?;
            let device = client.shell(&serial, "getprop ro.product.device").map_err(|e| e.to_string())?;
            let release = client.shell(&serial, "getprop ro.build.version.release").map_err(|e| e.to_string())?;
            let wlan = client.shell(&serial, "ip -f inet addr show wlan0").unwrap_or_default();
            let ip = parse_wlan_ip(&wlan).unwrap_or_else(|| "unavailable".to_owned());
            println!("Serial:  {serial}");
            println!("Device:  {} ({}) Android {}", model.trim(), device.trim(), release.trim());
            println!("Wi-Fi:   {ip}");
        }
        "apps" => {
            let filter = args.get(1).map(String::as_str);
            let serial = pick_serial(client, args.get(2).map(String::as_str).or(global_target), aliases)?;
            for pkg in client.list_apps(&serial).map_err(|e| e.to_string())? {
                if filter.is_none_or(|f| pkg.contains(f)) {
                    println!("{pkg}");
                }
            }
        }
        "launch" => {
            let pkg = args.get(1).ok_or_else(|| format!("usage: {prog} launch <package> [serial_or_alias]"))?;
            let serial = pick_serial(client, args.get(2).map(String::as_str).or(global_target), aliases)?;
            client.launch_app(&serial, pkg).map_err(|e| e.to_string())?;
            println!("Launched {pkg} on {serial}");
        }
        "ls" => {
            let remote = args.get(1).map(String::as_str).unwrap_or("/sdcard");
            let serial = pick_serial(client, args.get(2).map(String::as_str).or(global_target), aliases)?;
            for e in client.sync_list(&serial, remote).map_err(|e| e.to_string())? {
                if e.name != "." && e.name != ".." {
                    println!("{:>10}  {:o}  {}", e.size, e.mode, e.name);
                }
            }
        }
        "pull" => {
            let remote = args.get(1).ok_or_else(|| format!("usage: {prog} pull <remote_path> [local_path] [serial_or_alias]"))?;
            let basename = remote
                .rsplit('/')
                .next()
                .filter(|s| !s.is_empty())
                .unwrap_or("pulled.bin");
            let local_arg = args.get(2).map(String::as_str).unwrap_or(basename);
            let local_path = if Path::new(local_arg).is_dir() {
                Path::new(local_arg).join(basename)
            } else {
                PathBuf::from(local_arg)
            };
            let serial = pick_serial(client, args.get(3).map(String::as_str).or(global_target), aliases)?;
            let bytes = client.sync_recv(&serial, remote).map_err(|e| e.to_string())?;
            fs::write(&local_path, &bytes).map_err(|e| e.to_string())?;
            println!("Pulled {remote} -> {} ({} bytes)", local_path.display(), bytes.len());
        }
        _ => unreachable!("routed by dispatcher: {cmd}"),
    }
    Ok(())
}
