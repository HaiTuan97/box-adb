use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Cursor, Read};
use std::path::Path;
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use box_adb::AdbClient;
use box_proto::scale_image_for_max_size;
use image::{ImageFormat, ImageReader, imageops::FilterType};
use serde_json::{Value, json};

static STAY_AWAKE_ORIGINAL: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());
pub const MAX_PUSH_BYTES: u64 = 64 * 1024 * 1024;

pub fn checked_shell(adb: &AdbClient, serial: &str, command: &str) -> Result<String, String> {
    let result = adb.shell_v2(serial, command).map_err(|e| e.to_string())?;
    let output = String::from_utf8_lossy(&result.stdout);
    match result.exit_code {
        Some(0) => Ok(output.into_owned()),
        Some(code) => {
            let error = String::from_utf8_lossy(&result.stderr);
            Err(format!(
                "Android command exited with {code}: {}",
                if error.trim().is_empty() {
                    output.trim()
                } else {
                    error.trim()
                }
            ))
        }
        None => Err("Android command outcome unavailable: missing exit status".into()),
    }
}

pub fn command_power_state(adb: &AdbClient, serial: &str) -> Result<bool, String> {
    let output = checked_shell(adb, serial, "dumpsys power")?;
    let wakefulness = output
        .lines()
        .find_map(|line| line.trim().strip_prefix("mWakefulness="));
    match wakefulness {
        Some("Awake") => Ok(true),
        Some("Asleep" | "Dozing" | "Dreaming") => Ok(false),
        _ => Err("Android wakefulness could not be determined".into()),
    }
}

pub fn change_screen(adb: &AdbClient, serial: &str, state: &str) -> Result<(), String> {
    let key = match state {
        "off" => "KEYCODE_SLEEP",
        "on" | "wake" => "KEYCODE_WAKEUP",
        _ => return Err(format!("invalid screen state: {state}")),
    };
    checked_shell(adb, serial, &format!("input keyevent {key}"))?;
    let expected_awake = state != "off";
    for _ in 0..15 {
        if command_power_state(adb, serial)? == expected_awake {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(100));
    }
    Err(format!(
        "screen state '{state}' was not confirmed on {serial}"
    ))
}

pub fn physical_display_id(adb: &AdbClient, serial: &str) -> Result<u64, String> {
    let input = checked_shell(adb, serial, "dumpsys input")?;
    input
        .lines()
        .filter(|line| line.contains("displayId=0,"))
        .find_map(|line| {
            line.split_once("uniqueId=local:")?
                .1
                .split(',')
                .next()?
                .parse()
                .ok()
        })
        .ok_or_else(|| "current Android physical display id is unavailable".into())
}

pub fn capture_screencap(adb: &AdbClient, serial: &str) -> Result<Vec<u8>, String> {
    let command = match physical_display_id(adb, serial) {
        Ok(id) => format!("screencap -p -d {id}"),
        Err(_) => "screencap -p".to_owned(),
    };
    let result = adb.shell_v2(serial, &command).map_err(|e| e.to_string())?;
    if result.exit_code.is_some_and(|code| code != 0) {
        return Err(format!("Android screencap failed: {}", result.stderr_lossy()));
    }
    Ok(result.stdout)
}

pub fn verify_physical_power(
    adb: &AdbClient,
    serial: &str,
    id: u64,
    enabled: bool,
) -> Result<(), String> {
    let heading = format!("Display {id}");
    for _ in 0..5 {
        let state = checked_shell(adb, serial, "dumpsys SurfaceFlinger")?;
        let mode = state
            .lines()
            .map(str::trim)
            .skip_while(|line| *line != heading)
            .skip(1)
            .take_while(|line| !line.starts_with("Display "))
            .find_map(|line| line.strip_prefix("powerMode="));
        let expected = if enabled { "on" } else { "off" };
        if mode.is_some_and(|mode| mode.eq_ignore_ascii_case(expected)) {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(120));
    }
    Err(format!(
        "physical display {id} did not report {} on {serial}",
        if enabled { "on" } else { "off" }
    ))
}

fn valid_setting(raw: &str) -> Result<&str, String> {
    let raw = raw.trim();
    if raw == "null" || raw.parse::<i32>().is_ok() {
        Ok(raw)
    } else {
        Err("unexpected Android stay-awake state".into())
    }
}

pub fn set_stay_awake(adb: &AdbClient, serial: &str, enabled: bool) -> Result<(), String> {
    let mut originals = STAY_AWAKE_ORIGINAL
        .lock()
        .map_err(|_| "stay-awake lock poisoned")?;
    if !originals.contains_key(serial) {
        let original = checked_shell(adb, serial, "settings get global stay_on_while_plugged_in")?;
        originals.insert(serial.to_owned(), valid_setting(&original)?.to_owned());
    }
    let desired = if enabled { "7" } else { "0" };
    checked_shell(
        adb,
        serial,
        &format!("settings put global stay_on_while_plugged_in {desired}"),
    )?;
    let observed = checked_shell(adb, serial, "settings get global stay_on_while_plugged_in")?;
    if observed.trim() != desired {
        return Err("stay-awake setting did not persist".into());
    }
    Ok(())
}

pub fn restore_stay_awake() {
    if let Ok(mut originals) = STAY_AWAKE_ORIGINAL.lock() {
        let Ok(adb) = AdbClient::connect_default() else {
            return;
        };
        for (serial, original) in std::mem::take(&mut *originals) {
            let command = if original == "null" {
                "settings delete global stay_on_while_plugged_in".to_owned()
            } else {
                format!("settings put global stay_on_while_plugged_in {original}")
            };
            if let Err(error) = checked_shell(&adb, &serial, &command) {
                eprintln!("could not restore stay-awake on {serial}: {error}");
            }
        }
    }
}

pub fn stop_app(
    adb: &AdbClient,
    serial: &str,
    package: &str,
    clear: bool,
    confirmed: bool,
) -> Result<Value, String> {
    super::validate_package_name(package)?;
    if clear && !confirmed {
        return Err("clear_data requires confirm=true".into());
    }
    let user = checked_shell(adb, serial, "am get-current-user")?;
    let user: u32 = user.trim().parse().map_err(|_| "invalid Android user id")?;
    checked_shell(adb, serial, &format!("pm path --user {user} {package}"))?;
    if !confirmed {
        let activities = checked_shell(adb, serial, "dumpsys activity activities")?;
        let mut active = activities
            .lines()
            .filter(|line| {
                line.contains("topResumedActivity")
                    || line.contains("mResumedActivity")
                    || line.contains("ResumedActivity:")
            })
            .peekable();
        if active.peek().is_none() {
            return Err(
                "foreground app could not be determined; explicit confirmation required".into(),
            );
        }
        if active.any(|line| {
            line.split_whitespace()
                .any(|part| part.split_once('/').is_some_and(|(pkg, _)| pkg == package))
        }) {
            return Err("stopping a foreground app requires confirm=true".into());
        }
    }
    checked_shell(
        adb,
        serial,
        &format!("am force-stop --user {user} {package}"),
    )?;
    if clear {
        let output = checked_shell(adb, serial, &format!("pm clear --user {user} {package}"))?;
        if output.trim() != "Success" {
            return Err(format!(
                "Android did not confirm data reset for {package}: {}",
                output.trim()
            ));
        }
    }
    let state = checked_shell(adb, serial, &format!("dumpsys package {package}"))?;
    let user_marker = format!("User {user}:");
    if !state.lines().any(|line| {
        line.trim_start().starts_with(&user_marker)
            && line.split_whitespace().any(|field| field == "stopped=true")
    }) {
        return Err(format!(
            "Android did not confirm the stopped state for {package}"
        ));
    }
    Ok(json!({ "stopped": package, "clear_data": clear, "serial": serial, "transport": "adb" }))
}

pub fn screenshot_output(
    bytes: Vec<u8>,
    path: &Path,
    max_size: u16,
    transport: &str,
) -> Result<Value, String> {
    let desired = match path.extension().and_then(|ext| ext.to_str()) {
        Some(ext) if ext.eq_ignore_ascii_case("png") => ImageFormat::Png,
        Some(ext) if !ext.eq_ignore_ascii_case("jpg") && !ext.eq_ignore_ascii_case("jpeg") => {
            return Err("screenshot save_path must use .jpg, .jpeg or .png".into());
        }
        _ => ImageFormat::Jpeg,
    };
    let format = image::guess_format(&bytes).map_err(|e| e.to_string())?;
    let reader = ImageReader::with_format(Cursor::new(&bytes), format);
    let (width, height) = reader.into_dimensions().map_err(|e| e.to_string())?;
    let target = scale_image_for_max_size(
        u16::try_from(width).map_err(|_| "screenshot width out of range")?,
        u16::try_from(height).map_err(|_| "screenshot height out of range")?,
        max_size,
    )
    .map_err(|e| e.to_string())?;
    let (w, h) = (u32::from(target.0), u32::from(target.1));
    let data = if (w, h) == (width, height) && format == desired {
        bytes
    } else {
        let frame = ImageReader::with_format(Cursor::new(&bytes), format)
            .decode()
            .map_err(|e| e.to_string())?;
        let frame = if (w, h) == (width, height) {
            frame
        } else {
            frame.resize_exact(w, h, FilterType::Triangle)
        };
        let mut out = Cursor::new(Vec::new());
        if desired == ImageFormat::Jpeg {
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85)
                .encode_image(&frame.to_rgb8())
                .map_err(|e| e.to_string())?;
        } else {
            frame
                .write_to(&mut out, desired)
                .map_err(|e| e.to_string())?;
        }
        out.into_inner()
    };
    std::fs::write(path, &data).map_err(|e| e.to_string())?;
    Ok(json!({
        "saved": path, "width": w, "height": h, "bytes": data.len(),
        "format": if desired == ImageFormat::Png { "png" } else { "jpeg" }, "transport": transport
    }))
}

pub fn read_upload(path: &str) -> Result<Vec<u8>, String> {
    if !std::fs::metadata(path)
        .map_err(|e| e.to_string())?
        .is_file()
    {
        return Err("local_path must be a regular file".into());
    }
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let metadata = file.metadata().map_err(|e| e.to_string())?;
    if !metadata.is_file() {
        return Err("local_path must be a regular file".into());
    }
    if metadata.len() > MAX_PUSH_BYTES {
        return Err("file exceeds 64 MiB limit".into());
    }
    let mut data = vec![0; metadata.len() as usize];
    file.read_exact(&mut data).map_err(|e| e.to_string())?;
    if file.read(&mut [0]).map_err(|e| e.to_string())? != 0 {
        return Err("file grew during upload preparation; retry with a stable file".into());
    }
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{DynamicImage, RgbImage};

    fn tmp_path(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("box-ops-{}-{name}", std::process::id()))
    }

    #[test]
    fn t14_07_fallback_png_produces_jpeg_and_honors_limit() {
        let mut png = Cursor::new(Vec::new());
        DynamicImage::ImageRgb8(RgbImage::new(100, 60))
            .write_to(&mut png, ImageFormat::Png)
            .unwrap();
        let out = tmp_path("fallback.jpg");
        for (limit, size) in [(0, (100, 60)), (50, (50, 30))] {
            let info = screenshot_output(png.get_ref().clone(), &out, limit, "screencap").unwrap();
            assert_eq!(info["format"], "jpeg");
            assert_eq!(info["width"], size.0);
            assert_eq!(info["height"], size.1);
            let image = ImageReader::open(&out)
                .unwrap()
                .with_guessed_format()
                .unwrap();
            assert_eq!(image.format(), Some(ImageFormat::Jpeg));
            assert_eq!(image.into_dimensions().unwrap(), size);
        }
        std::fs::remove_file(out).unwrap();
    }

    #[test]
    fn t15_07_rejects_large_file_before_reading_and_keeps_small_file() {
        let path = tmp_path("upload.bin");
        {
            let file = File::create(&path).unwrap();
            file.set_len(MAX_PUSH_BYTES + 1).unwrap();
        }
        assert!(
            read_upload(path.to_str().unwrap())
                .unwrap_err()
                .contains("64 MiB")
        );
        std::fs::write(&path, b"fixture").unwrap();
        assert_eq!(read_upload(path.to_str().unwrap()).unwrap(), b"fixture");
        std::fs::remove_file(path).unwrap();
    }
}
