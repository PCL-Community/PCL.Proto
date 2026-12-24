//! Automatic JVM memory estimation and system memory probing.

use std::path::Path;

use crate::minecraft::{instance::McInstance, mod_loader::ModLoaderType};

/// Snapshot of host physical memory in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SystemMemory {
    pub total_bytes: u64,
    pub available_bytes: u64,
}

/// Read the host's current total and available physical memory.
pub fn system_memory() -> Option<SystemMemory> {
    let mut system = sysinfo::System::new().ok()?;
    system.refresh_memory();
    let total_bytes = system.total_memory();
    let available_bytes = system.available_memory().min(total_bytes);
    Some(SystemMemory {
        total_bytes,
        available_bytes,
    })
}

/// Compute recommended maximum JVM memory (in MiB) using PCL2-CE's stepped allocation curve.
pub fn automatic(
    available_bytes: u64,
    modded: bool,
    optifine: bool,
    mod_count: usize,
) -> Result<usize, String> {
    if available_bytes == 0 {
        return Err("Available physical memory is unavailable".into());
    }
    let mods = mod_count as f64;
    let (min, t1, t2, t3) = if modded {
        (
            0.5 + mods / 150.0,
            1.5 + mods / 90.0,
            2.7 + mods / 50.0,
            4.5 + mods / 25.0,
        )
    } else if optifine {
        (0.5, 1.5, 3.0, 5.0)
    } else {
        (0.5, 1.5, 2.5, 4.0)
    };
    let mut available = (available_bytes as f64 / 1_073_741_824.0 * 10.0).round() / 10.0;
    let mut given: f64 = 0.0;
    for (delta, ratio) in [(t1, 1.0), (t2 - t1, 0.7), (t3 - t2, 0.4), (t3, 0.15)] {
        given += (available * ratio).min(delta);
        available -= delta / ratio;
        if available < 0.1 {
            break;
        }
    }
    Ok(((given.max(min) * 10.0).round() / 10.0 * 1024.0).floor() as usize)
}

/// Compute automatic maximum JVM memory (in MiB) for an instance and its resolved game directory.
pub fn automatic_for_instance(
    available_bytes: u64,
    instance: &McInstance,
    game_directory: &Path,
) -> Result<usize, String> {
    let modded = matches!(
        instance.plugin_type,
        ModLoaderType::Forge
            | ModLoaderType::NeoForge
            | ModLoaderType::Fabric
            | ModLoaderType::LegacyFabric
            | ModLoaderType::Quilt
    );
    let mut mod_count = 0;
    if modded {
        match std::fs::read_dir(game_directory.join("mods")) {
            Ok(entries) => {
                for entry in entries {
                    let entry = entry.map_err(|error| error.to_string())?;
                    if entry
                        .file_type()
                        .map_err(|error| error.to_string())?
                        .is_file()
                    {
                        mod_count += 1;
                    }
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(format!(
                    "Cannot inspect mods for memory allocation: {error}"
                ));
            }
        }
    }
    automatic(
        available_bytes,
        modded,
        matches!(instance.plugin_type, ModLoaderType::Optifine),
        mod_count,
    )
}

/// Apply 32-bit JVM memory ceiling (1024 MiB) and clamp initial heap to maximum heap.
pub fn clamp_for_architecture(
    maximum_mib: usize,
    initial_mib: Option<usize>,
    is_64_bit: bool,
) -> (usize, Option<usize>) {
    let maximum = if is_64_bit {
        maximum_mib
    } else {
        maximum_mib.min(1024)
    };
    (maximum, initial_mib.map(|value| value.min(maximum)))
}
