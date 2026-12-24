//! Upgrades old `vm.toml` files to the current schema.
//!
//! Each step turns version `n` into `n + 1` on the raw TOML value. To change the
//! schema: bump [`SCHEMA_VERSION`], add a step to [`STEPS`] and a fixture test.

use crate::config::{NetworkConfig, VmConfig, SCHEMA_VERSION};
use crate::{Error, Result};

/// A step from version `n` (its index + 1) to `n + 1`.
type Step = fn(toml::Table) -> Result<toml::Table>;

/// `STEPS[0]` upgrades v1 to v2, and so on.
const STEPS: &[Step] = &[v1_to_v2];

/// v2 has a list of network cards: `[network]` becomes the only entry of `[[networks]]`.
/// v1's mode `none` (no card) becomes an empty list; a missing section was v1's default card.
fn v1_to_v2(mut table: toml::Table) -> Result<toml::Table> {
    let card = match table.remove("network") {
        Some(toml::Value::Table(net)) => match net.get("mode").and_then(toml::Value::as_str) {
            Some("none") => None,
            _ => Some(net),
        },
        Some(_) => return Err(invalid("network must be a table")),
        None => Some(
            toml::Table::try_from(NetworkConfig::default()).map_err(|e| invalid(&e.to_string()))?,
        ),
    };
    let cards = card.map(toml::Value::Table).into_iter().collect();
    table.insert("networks".into(), toml::Value::Array(cards));
    Ok(table)
}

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
            "This VM was made by a newer version of Jellybean (schema {version}, this app knows {SCHEMA_VERSION})."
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
        assert_eq!(vm.networks.len(), 1);
        assert_eq!(vm.networks[0].mode, NetworkMode::User);
        assert_eq!(vm.networks[0].mac, "52:54:00:12:34:56");
        assert_eq!(vm.networks[0].port_forwards[0].guest_port, 22);
        assert!(vm.shared_dirs.is_empty());
    }

    #[test]
    fn v1_without_a_card_or_section() {
        let none = V1.replace("mode = \"user\"", "mode = \"none\"");
        assert!(parse(&none).unwrap().networks.is_empty());
        let start = V1.find("[network]").unwrap();
        let missing = &V1[..start];
        let vm = parse(missing).unwrap();
        assert_eq!(vm.networks.len(), 1);
        assert_eq!(vm.networks[0].mode, NetworkMode::User);
        assert!(vm.networks[0].mac.starts_with("52:54:00:"));
    }

    #[test]
    fn current_schema_is_identity() {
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
