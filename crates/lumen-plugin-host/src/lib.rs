//! Local plugin runtime. Trust anchors and shell aliases are supplied by the
//! distributor. An empty policy supports user-installed packages only.
pub mod activation;
pub mod gui;
pub mod plugins;
#[cfg(windows)]
mod watch;
#[cfg(windows)]
pub use watch::watch_registry;

#[derive(Clone, Copy)]
pub struct Policy {
    pub host_version: &'static str,
    /// Approved installer descriptor SHA-256 digests, never an automatic directory scan.
    pub bundled: &'static [(&'static str, &'static str)],
    pub reserved: &'static [&'static str],
    pub aliases: &'static [&'static str],
}

impl Policy {
    pub const fn empty(host_version: &'static str) -> Self {
        Self {
            host_version,
            bundled: &[],
            reserved: &[],
            aliases: &[],
        }
    }
}
pub mod navigation;
