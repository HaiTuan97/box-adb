//! Host-side client for communicating with `device-server` over forwarded TCP.

pub mod agent;

mod client;
mod error;
#[cfg(feature = "legacy-shim")]
mod shim;

#[cfg(test)]
mod tests;

pub use client::RemoteClient;
pub use error::RemoteError;
#[cfg(feature = "legacy-shim")]
pub use shim::{ShimSession, connect_shim};
