use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::minecraft::instance::McInstance;

pub fn discover_repositories(
    known: &[McFolder],
    portable: Option<&Path>,
    official: Option<&Path>,
) -> Vec<McFolder> {
    let mut discovered: Vec<McFolder> = Vec::new();
    for (name, path, needs_versions) in [
        (".minecraft", portable, false),
        ("Official Launcher", official, true),
    ] {
        let Some(path) = path
            .filter(|path| path.is_dir() && (!needs_versions || path.join("versions").is_dir()))
        else {
            continue;
        };
        let Ok(path) = crate::utils::canonicalize(path) else {
            continue;
        };
        if known.iter().chain(&discovered).any(|repo| {
            repo.path == path
                || crate::utils::canonicalize(&repo.path).is_ok_and(|existing| existing == path)
        }) {
            continue;
        }
        discovered.push(McFolder {
            name: name.into(),
            path,
            kind: McFolderType::Original,
        });
    }
    discovered
}

/// Provenance of a Minecraft folder, mirroring CE `ModFolder.McFolder.Types`.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum McFolderType {
    Original,
    RenamedOriginal,
    #[default]
    Custom,
}

/// A `.minecraft` folder, not a single version folder.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct McFolder {
    pub name: String,
    pub path: PathBuf,
    #[serde(default)]
    pub kind: McFolderType,
}

impl McFolder {
    pub fn new(name: &str, path: PathBuf) -> Self {
        Self {
            name: name.to_string(),
            path,
            kind: McFolderType::Custom,
        }
    }
    /// Scan on request: installs and external launchers can change this directory.
    pub fn game_instances(&self) -> Vec<McInstance> {
        let versions_folder = self.path.join("versions");
        let entries = match fs::read_dir(&versions_folder) {
            Ok(entries) => entries,
            Err(error) => {
                log::debug!("Cannot scan {}: {error}", versions_folder.display());
                return Vec::new();
            }
        };
        let mut instances = Vec::new();
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    log::warn!("Cannot read instance entry: {error}");
                    continue;
                }
            };
            if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                continue;
            }
            match McInstance::from_version_folder(&entry.path(), self) {
                Ok(instance) => instances.push(instance),
                Err(error) => log::debug!(
                    "Skipping incomplete or invalid instance {}: {error:?}",
                    entry.path().display()
                ),
            }
        }
        instances.sort_by(|a, b| a.name.cmp(&b.name));
        instances
    }

    pub fn game_instance_named(&self, name: &str) -> Option<McInstance> {
        if name.is_empty() || matches!(name, "." | "..") || name.contains(['/', '\\']) {
            return None;
        }
        let entry = fs::read_dir(self.path.join("versions"))
            .ok()?
            .filter_map(Result::ok)
            .find(|entry| {
                entry.file_name() == std::ffi::OsStr::new(name)
                    && entry.file_type().is_ok_and(|kind| kind.is_dir())
            })?;
        McInstance::from_version_folder(&entry.path(), self).ok()
    }

    /// Verify that `instance.directory` is a direct, non-symlink canonical child of `<repo>/versions`.
    pub fn verify_instance_directory(&self, instance: &McInstance) -> Result<PathBuf, String> {
        let versions = self
            .path
            .join("versions")
            .canonicalize()
            .map_err(|error| error.to_string())?;
        let path = instance
            .directory
            .canonicalize()
            .map_err(|error| error.to_string())?;
        if path.parent() != Some(versions.as_path())
            || fs::symlink_metadata(&instance.directory)
                .map_err(|error| error.to_string())?
                .file_type()
                .is_symlink()
        {
            return Err("Instance directory is not a direct, canonical child of versions".into());
        }
        Ok(path)
    }

    /// Move an instance directory inside this repository to the OS trash after verifying containment.
    pub fn delete_instance(&self, instance: &McInstance) -> Result<(), String> {
        let path = self.verify_instance_directory(instance)?;
        trash::delete(&path).map_err(|error| error.to_string())
    }

    /// Safely rename an instance directory, its version JSON, and JAR, rolling back if invalid.
    pub fn rename_instance(
        &self,
        instance: &McInstance,
        new_name: &str,
    ) -> Result<McInstance, String> {
        crate::io::files::validate_file_name(new_name).map_err(|error| error.to_string())?;
        let old_name = &instance.name;
        if new_name == old_name {
            return Ok(instance.clone());
        }
        let old_directory = self.verify_instance_directory(instance)?;
        let new_directory = self.path.join("versions").join(new_name);
        if new_directory.exists() {
            let target = new_directory
                .canonicalize()
                .map_err(|error| error.to_string())?;
            if old_name.to_lowercase() != new_name.to_lowercase() || target != old_directory {
                return Err("An instance with that name already exists".into());
            }
        }
        super::rename_instance_files(&instance.directory, &new_directory, old_name, new_name)?;
        match McInstance::from_version_folder(&new_directory, self) {
            Ok(refreshed) => Ok(refreshed),
            Err(_) => {
                let rollback = super::rename_instance_files(
                    &new_directory,
                    &instance.directory,
                    new_name,
                    old_name,
                );
                Err(match rollback {
                    Ok(()) => "The renamed instance is no longer valid".into(),
                    Err(error) => {
                        format!(
                            "The renamed instance is no longer valid; rollback failed: {error}"
                        )
                    }
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_uses_directory_name_when_metadata_ids_match() {
        let root =
            std::env::temp_dir().join(format!("pcl-repo-identities-{}", uuid::Uuid::new_v4()));
        for name in ["first", "second"] {
            let dir = root.join("versions").join(name);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join(format!("{name}.json")), r#"{"id":"same"}"#).unwrap();
            fs::write(dir.join(format!("{name}.jar")), b"jar").unwrap();
        }
        let repo = McFolder::new("test", root.clone());
        assert_eq!(repo.game_instances().len(), 2);
        let selected = repo.game_instance_named("second").unwrap();
        assert_eq!(selected.id, "same");
        assert_eq!(selected.directory, root.join("versions/second"));
        assert!(repo.game_instance_named("same").is_none());
        fs::remove_dir_all(root).unwrap();
    }
}
