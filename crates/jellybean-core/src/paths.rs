//! Well-known locations.

use std::path::PathBuf;

/// The default VM library: `~/Library/Application Support/Jellybean/VMs` on macOS
/// (the platform data dir elsewhere). Created by [`crate::library::Library::open`].
pub fn default_library_dir() -> Option<PathBuf> {
    directories::BaseDirs::new().map(|d| d.data_dir().join("Jellybean").join("VMs"))
}

/// The preferences file: `~/Library/Application Support/Jellybean/preferences.toml`
/// on macOS. It sits next to the default library, not in it, so moving the library
/// leaves it in place.
pub fn preferences_file() -> Option<PathBuf> {
    directories::BaseDirs::new().map(|d| d.data_dir().join("Jellybean").join("preferences.toml"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn library_dir_ends_in_jellybean_vms() {
        let p = super::default_library_dir().expect("home dir");
        assert!(p.ends_with("Jellybean/VMs"), "{}", p.display());
        #[cfg(target_os = "macos")]
        assert!(p.to_string_lossy().contains("Library/Application Support"));
    }
}
