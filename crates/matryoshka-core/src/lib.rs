//! Core logic of Matryoshka: VM model, QEMU argument building and host detection.
//! Everything here is GUI-free so it can be unit-tested.

#[cfg(test)]
mod tests {
    #[test]
    fn crate_compiles() {
        assert_eq!(env!("CARGO_PKG_NAME"), "matryoshka-core");
    }
}
