//! Async client for the QEMU Machine Protocol (QMP). Implemented in M2.3.

#[cfg(test)]
mod tests {
    #[test]
    fn crate_compiles() {
        assert_eq!(env!("CARGO_PKG_NAME"), "matryoshka-qmp");
    }
}
