//! Dedicated Windows Player deployment and reviewed overrides.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

mod archive;
mod integrity;
mod network;
pub mod download;
pub mod flags;
pub mod install;
pub mod isolation;
pub mod launch;
pub mod matchmaking;
pub mod profiles;
pub mod selfupdate;
pub mod wiki;
pub mod storage;
pub mod version;
#[cfg(test)]
mod tests;
