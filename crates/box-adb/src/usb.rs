//! Pure-Rust Direct USB ADB transport (`--direct-usb`) powered by `nusb` (zero `libusb` C dep).
//!
//! Discovers Android devices exposing the standard ADB USB interface
//! (`class=0xFF, subclass=0x42, protocol=0x01`) directly over USB without talking to the
//! Platform Tools ADB server (`127.0.0.1:5037`), and implements the 24-byte ADB USB packet layer.

use crate::AdbError;

pub const ADB_USB_CLASS: u8 = 0xFF;
pub const ADB_USB_SUBCLASS: u8 = 0x42;
pub const ADB_USB_PROTOCOL: u8 = 0x01;

pub const CMD_CNXN: u32 = 0x4E58_4E43; // "CNXN"
pub const CMD_AUTH: u32 = 0x4854_5541; // "AUTH"
pub const CMD_OPEN: u32 = 0x4E45_504F; // "OPEN"
pub const CMD_OKAY: u32 = 0x5941_4B4F; // "OKAY"
pub const CMD_CLSE: u32 = 0x4553_4C43; // "CLSE"
pub const CMD_WRTE: u32 = 0x4554_5257; // "WRTE"

pub const ADB_PROTOCOL_VERSION: u32 = 0x0100_0001;
pub const ADB_MAX_PAYLOAD: u32 = 1024 * 1024;
pub const USB_HEADER_LEN: usize = 24;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsbAdbDeviceInfo {
    pub serial: Option<String>,
    pub vendor_id: u16,
    pub product_id: u16,
    pub manufacturer: Option<String>,
    pub product: Option<String>,
    pub interface_number: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdbUsbHeader {
    pub command: u32,
    pub arg0: u32,
    pub arg1: u32,
    pub data_length: u32,
    pub data_crc32: u32,
    pub magic: u32,
}

impl AdbUsbHeader {
    pub fn new(command: u32, arg0: u32, arg1: u32, payload: &[u8]) -> Self {
        Self {
            command,
            arg0,
            arg1,
            data_length: payload.len() as u32,
            data_crc32: payload_checksum(payload),
            magic: command ^ 0xFFFF_FFFF,
        }
    }

    pub fn encode(&self) -> [u8; USB_HEADER_LEN] {
        let mut out = [0u8; USB_HEADER_LEN];
        out[0..4].copy_from_slice(&self.command.to_le_bytes());
        out[4..8].copy_from_slice(&self.arg0.to_le_bytes());
        out[8..12].copy_from_slice(&self.arg1.to_le_bytes());
        out[12..16].copy_from_slice(&self.data_length.to_le_bytes());
        out[16..20].copy_from_slice(&self.data_crc32.to_le_bytes());
        out[20..24].copy_from_slice(&self.magic.to_le_bytes());
        out
    }

    pub fn decode(raw: &[u8; USB_HEADER_LEN]) -> Result<Self, AdbError> {
        let command = u32::from_le_bytes(raw[0..4].try_into().unwrap());
        let arg0 = u32::from_le_bytes(raw[4..8].try_into().unwrap());
        let arg1 = u32::from_le_bytes(raw[8..12].try_into().unwrap());
        let data_length = u32::from_le_bytes(raw[12..16].try_into().unwrap());
        let data_crc32 = u32::from_le_bytes(raw[16..20].try_into().unwrap());
        let magic = u32::from_le_bytes(raw[20..24].try_into().unwrap());
        if magic != (command ^ 0xFFFF_FFFF) {
            return Err(AdbError::BadStatus("invalid ADB USB packet magic".to_owned()));
        }
        if data_length > ADB_MAX_PAYLOAD {
            return Err(AdbError::BadStatus(format!(
                "ADB USB payload too large: {data_length}"
            )));
        }
        Ok(Self {
            command,
            arg0,
            arg1,
            data_length,
            data_crc32,
            magic,
        })
    }
}

/// Legacy ADB USB header checksum (wrapping byte sum).
pub fn payload_checksum(data: &[u8]) -> u32 {
    data.iter().fold(0u32, |acc, &b| acc.wrapping_add(u32::from(b)))
}

/// Build an ADB USB `CNXN` banner packet (`host::features=shell_v2,cmd,stat_v2`).
pub fn build_cnxn_packet() -> (AdbUsbHeader, Vec<u8>) {
    let banner = b"host::features=shell_v2,cmd,stat_v2\0".to_vec();
    let hdr = AdbUsbHeader::new(CMD_CNXN, ADB_PROTOCOL_VERSION, ADB_MAX_PAYLOAD, &banner);
    (hdr, banner)
}

/// Enumerate directly attached Android ADB devices over USB (bypassing ADB server `5037`).
#[cfg(feature = "direct-usb")]
pub fn list_usb_adb_devices() -> Result<Vec<UsbAdbDeviceInfo>, AdbError> {
    use nusb::MaybeFuture;

    let iter = nusb::list_devices()
        .wait()
        .map_err(|e| AdbError::BadStatus(format!("nusb list_devices failed: {e}")))?;
    let mut found = Vec::new();
    for dev in iter {
        let adb_iface = dev.interfaces().find(|i| {
            i.class() == ADB_USB_CLASS
                && i.subclass() == ADB_USB_SUBCLASS
                && i.protocol() == ADB_USB_PROTOCOL
        });
        if let Some(iface) = adb_iface {
            found.push(UsbAdbDeviceInfo {
                serial: dev.serial_number().map(str::to_owned),
                vendor_id: dev.vendor_id(),
                product_id: dev.product_id(),
                manufacturer: dev.manufacturer_string().map(str::to_owned),
                product: dev.product_string().map(str::to_owned),
                interface_number: iface.interface_number(),
            });
        }
    }
    Ok(found)
}

#[cfg(not(feature = "direct-usb"))]
pub fn list_usb_adb_devices() -> Result<Vec<UsbAdbDeviceInfo>, AdbError> {
    Err(AdbError::BadStatus(
        "built without `direct-usb` feature".to_owned(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adb_usb_header_roundtrip_and_magic_validation() {
        let (hdr, payload) = build_cnxn_packet();
        assert_eq!(hdr.command, CMD_CNXN);
        assert_eq!(hdr.data_length as usize, payload.len());
        assert_eq!(hdr.data_crc32, payload_checksum(&payload));
        assert_eq!(hdr.magic, CMD_CNXN ^ 0xFFFF_FFFF);

        let encoded = hdr.encode();
        let decoded = AdbUsbHeader::decode(&encoded).unwrap();
        assert_eq!(decoded, hdr);

        let mut bad = encoded;
        bad[20] ^= 0xFF;
        assert!(AdbUsbHeader::decode(&bad).is_err());
    }

    #[test]
    fn list_usb_adb_devices_runs_without_panicking() {
        let res = list_usb_adb_devices();
        assert!(res.is_ok(), "nusb enumeration should succeed: {res:?}");
    }
}
