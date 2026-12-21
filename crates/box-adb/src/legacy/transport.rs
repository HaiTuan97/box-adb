//! Transport selection between the native client and the legacy backends.

use crate::AdbClient;
use crate::device::DeviceInfo;
use crate::error::AdbError;

/// Backend selection for the CLI transport.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Transport {
    /// Pure-Rust ADB client (default).
    #[default]
    Native,
    /// Official Platform Tools `adb` executable (feature `legacy-cli`).
    LegacyCli,
    /// Old Java shim (`android-shim/Server.java`, feature `legacy-shim`).
    LegacyShim,
}

impl Transport {
    /// Parse `native`, `legacy-cli` or `legacy-shim`.
    pub fn parse(value: &str) -> Result<Self, AdbError> {
        match value.trim() {
            "native" => Ok(Self::Native),
            "legacy-cli" => Ok(Self::LegacyCli),
            "legacy-shim" => Ok(Self::LegacyShim),
            other => Err(AdbError::BadStatus(format!(
                "unknown transport: {other} (expected native, legacy-cli or legacy-shim)"
            ))),
        }
    }

    /// Read `BOX_ADB_TRANSPORT` when it is set and non-empty.
    pub fn from_env() -> Result<Option<Self>, AdbError> {
        match std::env::var("BOX_ADB_TRANSPORT") {
            Ok(value) if !value.trim().is_empty() => Self::parse(&value).map(Some),
            _ => Ok(None),
        }
    }

    /// List devices using this transport.
    pub fn devices(self) -> Result<Vec<DeviceInfo>, AdbError> {
        #[cfg(any(feature = "legacy-cli", feature = "legacy-shim"))]
        use super::AdbBackend;
        match self {
            Self::Native => AdbClient::connect_default()?.list_devices(),
            #[cfg(feature = "legacy-cli")]
            Self::LegacyCli => super::cli::LegacyCliBackend::new().devices(),
            #[cfg(feature = "legacy-shim")]
            Self::LegacyShim => super::shim::LegacyShimBackend::connect_default()?.devices(),
            #[allow(unreachable_patterns)]
            other => Err(AdbError::BadStatus(format!(
                "transport {other:?} is not enabled in this build"
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transport_parses_known_names_and_rejects_unknown() {
        assert_eq!(Transport::parse("native").unwrap(), Transport::Native);
        assert_eq!(Transport::parse(" legacy-cli ").unwrap(), Transport::LegacyCli);
        assert_eq!(Transport::parse("legacy-shim").unwrap(), Transport::LegacyShim);
        let err = Transport::parse("carrier-pigeon").unwrap_err();
        assert!(err.to_string().contains("carrier-pigeon"), "got {err}");
        assert_eq!(Transport::default(), Transport::Native);
    }
}
