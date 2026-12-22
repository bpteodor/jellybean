//! Upgrades old `vm.toml` files to the current schema.
//!
//! Each step turns version `n` into `n + 1` on the raw TOML value. To change the
//! schema: bump [`SCHEMA_VERSION`], add a step to [`STEPS`] and a fixture test.

use crate::config::{VmConfig, SCHEMA_VERSION};
use crate::{Error, Result};

/// A step from version `n` (its index + 1) to `n + 1`.
type Step = fn(toml::Table) -> Result<toml::Table>;

/// `STEPS[0]` upgrades v1 to v2, and so on. Empty while v1 is the only version.
const STEPS: &[Step] = &[];

/// Parses a `vm.toml` value of any known schema version into the current model.
pub fn migrate(value: toml::Value) -> Result<VmConfig> {
    let toml::Value::Table(mut table) = value else {
        return Err(invalid("the file is not a TOML table"));
    };
    let version = match table.get("schema_version") {
        Some(toml::Value::Integer(v)) if *v >= 1 => *v as u64,
        Some(_) => return Err(invalid("schema_version must be a positive integer")),
        None => return Err(invalid("schema_version is missing")),
    };
    if version > u64::from(SCHEMA_VERSION) {
        return Err(Error::InvalidConfig(format!(
            "This VM was made by a newer version of Matryoshka (schema {version}, this app knows {SCHEMA_VERSION})."
        )));
    }
    debug_assert_eq!(STEPS.len() + 1, SCHEMA_VERSION as usize);
    for step in &STEPS[(version as usize - 1)..] {
        table = step(table)?;
    }
    table.insert("schema_version".into(), i64::from(SCHEMA_VERSION).into());
    toml::Value::Table(table)
        .try_into()
        .map_err(|e: toml::de::Error| invalid(&e.to_string()))
}

fn invalid(why: &str) -> Error {
    Error::InvalidConfig(format!("vm.toml is not valid: {why}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{DriveKind, NetworkMode};
    use crate::Arch;

    const V1: &str = include_str!("../../tests/fixtures/vm_v1.toml");

    fn parse(text: &str) -> Result<VmConfig> {
        migrate(toml::from_str(text).unwrap())
    }

    #[test]
    fn v1_fixture_loads() {
        let vm = parse(V1).unwrap();
        assert_eq!(vm.schema_version, SCHEMA_VERSION);
        assert_eq!(vm.name, "Fixture Linux");
        assert_eq!(vm.arch, Arch::Aarch64);
        assert_eq!(vm.drives.len(), 2);
        assert_eq!(vm.drives[1].kind, DriveKind::Cdrom);
        assert_eq!(vm.network.mode, NetworkMode::User);
        assert_eq!(vm.network.port_forwards[0].guest_port, 22);
        assert!(vm.shared_dirs.is_empty());
    }

    #[test]
    fn v1_is_identity() {
        let vm = parse(V1).unwrap();
        let again = parse(&toml::to_string(&vm).unwrap()).unwrap();
        assert_eq!(again, vm);
    }

    #[test]
    fn rejects_missing_bad_or_newer_versions() {
        let no_version = V1.replace("schema_version = 1\n", "");
        assert!(parse(&no_version)
            .unwrap_err()
            .to_string()
            .contains("missing"));
        let zero = V1.replace("schema_version = 1", "schema_version = 0");
        assert!(parse(&zero).unwrap_err().to_string().contains("positive"));
        let newer = V1.replace("schema_version = 1", "schema_version = 99");
        assert!(parse(&newer)
            .unwrap_err()
            .to_string()
            .contains("newer version"));
    }
}
