//! Dedicated Player deployment and reviewed overrides.
//! Windows installs the signed WindowsPlayer. Linux keeps a private Sober Flatpak from Flathub.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(windows)]
mod archive;
#[cfg(windows)]
mod winhttp;
#[cfg(target_os="linux")]
#[path="linux/transport.rs"]
mod transport;
#[cfg(target_os="linux")]
#[path="linux/host.rs"]
pub mod host;
#[cfg_attr(target_os="linux",path="linux/integrity.rs")]
mod integrity;
mod network;
#[cfg_attr(target_os="linux",path="linux/download.rs")]
pub mod download;
pub mod flags;
#[cfg_attr(target_os="linux",path="linux/install.rs")]
pub mod install;
#[cfg_attr(target_os="linux",path="linux/isolation.rs")]
pub mod isolation;
#[cfg_attr(target_os="linux",path="linux/launch.rs")]
pub mod launch;
pub mod matchmaking;
pub mod profiles;
pub mod selfupdate;
pub mod wiki;
#[cfg_attr(target_os="linux",path="linux/storage.rs")]
mod paths;
pub mod storage;
#[cfg_attr(target_os="linux",path="linux/version.rs")]
pub mod version;
#[cfg(test)]
mod tests;
#[cfg(all(test,windows))]
mod windows_tests;
#[cfg(all(test,target_os="linux"))]
#[path="linux/tests.rs"]
mod linux_tests;
