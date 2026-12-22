//! IPC commands exposed to the UI. Each is registered in [`crate::specta_builder`].

/// The app's version, from Cargo.
#[tauri::command]
pub fn app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[cfg(test)]
mod tests {
    #[test]
    fn app_version_matches_cargo() {
        assert_eq!(super::app_version(), env!("CARGO_PKG_VERSION"));
    }
}
