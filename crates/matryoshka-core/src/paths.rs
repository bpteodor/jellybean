//! Well-known locations.

use std::path::PathBuf;

/// The default VM library: `~/Library/Application Support/Matryoshka/VMs` on macOS
/// (the platform data dir elsewhere). Created by [`crate::library::Library::open`].
pub fn default_library_dir() -> Option<PathBuf> {
    directories::BaseDirs::new().map(|d| d.data_dir().join("Matryoshka").join("VMs"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn library_dir_ends_in_matryoshka_vms() {
        let p = super::default_library_dir().expect("home dir");
        assert!(p.ends_with("Matryoshka/VMs"), "{}", p.display());
        #[cfg(target_os = "macos")]
        assert!(p.to_string_lossy().contains("Library/Application Support"));
    }
}
