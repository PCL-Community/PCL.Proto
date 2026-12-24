use pcl_core::minecraft::instance::McInstance;
use pcl_core::minecraft::launch::memory as core_memory;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum MemorySettings {
    Auto,
    Custom {
        maximum_mib: u32,
        initial_mib: Option<u32>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MemoryCustom {
    pub maximum_mib: u32,
    pub initial_mib: Option<u32>,
}

impl Default for MemoryCustom {
    fn default() -> Self {
        Self {
            maximum_mib: 3072,
            initial_mib: None,
        }
    }
}

impl MemoryCustom {
    pub fn from_settings(settings: Option<&MemorySettings>) -> Self {
        match settings {
            Some(MemorySettings::Custom {
                maximum_mib,
                initial_mib,
            }) => Self {
                maximum_mib: *maximum_mib,
                initial_mib: *initial_mib,
            },
            _ => Self::default(),
        }
    }
    pub fn validate(&self) -> Result<(), String> {
        if !(307..=49152).contains(&self.maximum_mib)
            || self
                .initial_mib
                .is_some_and(|value| !(307..=49152).contains(&value))
        {
            return Err("Invalid custom game memory allocation".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemorySnapshot {
    pub settings: Option<MemorySettings>,
    pub custom: MemoryCustom,
}

impl MemorySettings {
    pub fn validate(&self) -> Result<(), String> {
        let Self::Custom {
            maximum_mib,
            initial_mib,
        } = self
        else {
            return Ok(());
        };
        if !(307..=49152).contains(maximum_mib)
            || initial_mib.is_some_and(|value| value < 307 || value > *maximum_mib)
        {
            return Err("Invalid game memory allocation".into());
        }
        Ok(())
    }
}

pub use pcl_core::minecraft::launch::memory::automatic;

pub fn resolve(
    settings: &MemorySettings,
    available_bytes: u64,
    instance: &McInstance,
    game_directory: &std::path::Path,
    is_64_bit: bool,
) -> Result<(usize, Option<usize>), String> {
    settings.validate()?;
    let (maximum, initial) = match settings {
        MemorySettings::Custom {
            maximum_mib,
            initial_mib,
        } => (
            *maximum_mib as usize,
            initial_mib.map(|value| value as usize),
        ),
        MemorySettings::Auto => (
            core_memory::automatic_for_instance(available_bytes, instance, game_directory)?,
            None,
        ),
    };
    Ok(core_memory::clamp_for_architecture(
        maximum, initial, is_64_bit,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcl_core::minecraft::mod_loader::ModLoaderType;

    #[test]
    fn system_memory_is_available_for_auto_allocation() {
        let mem = core_memory::system_memory().expect("System reported no memory");
        assert!(mem.total_bytes > 0);
        assert!(
            mem.available_bytes > 0,
            "System reported no available physical memory"
        );
        assert!(automatic(mem.available_bytes, true, false, 0).is_ok());
    }
    #[test]
    fn ce_automatic_allocation_stages_and_validation() {
        const GIB: u64 = 1_073_741_824;
        assert_eq!(automatic(GIB, false, false, 0).unwrap(), 1024);
        assert_eq!(automatic(4 * GIB, false, false, 0).unwrap(), 2969);
        assert!(
            automatic(8 * GIB, true, false, 100).unwrap()
                > automatic(8 * GIB, false, false, 0).unwrap()
        );
        assert!(automatic(0, false, false, 0).is_err());
        assert!(
            MemorySettings::Custom {
                maximum_mib: 1024,
                initial_mib: Some(2048)
            }
            .validate()
            .is_err()
        );
    }

    #[test]
    fn automatic_counts_mods_in_the_resolved_game_directory() {
        use pcl_core::minecraft::instance::InstanceJava;
        let root = std::env::temp_dir().join(format!("pcl-memory-dir-{}", uuid::Uuid::new_v4()));
        let instance_dir = root.join("version");
        let shared_dir = root.join("shared");
        std::fs::create_dir_all(instance_dir.join("mods")).unwrap();
        std::fs::create_dir_all(shared_dir.join("mods")).unwrap();
        for index in 0..100 {
            std::fs::write(shared_dir.join("mods").join(format!("{index}.jar")), b"").unwrap();
        }
        let instance = McInstance {
            id: "test".into(),
            name: "test".into(),
            directory: instance_dir.clone(),
            jar_path: instance_dir.join("test.jar"),
            version: "1.0".into(),
            json_path: instance_dir.join("test.json"),
            natives_path: instance_dir.join("natives"),
            game_java: InstanceJava::Default,
            global_dir: shared_dir.clone(),
            plugin_type: ModLoaderType::Forge,
            plugins_version: Default::default(),
        };
        assert_eq!(
            resolve(
                &MemorySettings::Custom {
                    maximum_mib: 1536,
                    initial_mib: Some(1200)
                },
                0,
                &instance,
                &instance_dir,
                false
            )
            .unwrap(),
            (1024, Some(1024))
        );
        let available = 8 * 1_073_741_824;
        let isolated = resolve(
            &MemorySettings::Auto,
            available,
            &instance,
            &instance_dir,
            true,
        )
        .unwrap()
        .0;
        let shared = resolve(
            &MemorySettings::Auto,
            available,
            &instance,
            &shared_dir,
            true,
        )
        .unwrap()
        .0;
        assert_eq!(isolated, automatic(available, true, false, 0).unwrap());
        assert_eq!(shared, automatic(available, true, false, 100).unwrap());
        assert!(shared > isolated);
        std::fs::remove_dir_all(root).unwrap();
    }
}
