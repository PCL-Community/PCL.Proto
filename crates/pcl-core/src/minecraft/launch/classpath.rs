//! JVM classpath assembly for Minecraft launches.

use std::path::PathBuf;

use crate::minecraft::{
    instance::McInstance,
    launch::launcher::GameLaunchError,
    version::{McRuleContext, McVersion},
};

pub(crate) fn build_classpath(
    instance: &McInstance,
    details: &McVersion,
    context: &McRuleContext,
    head: &[PathBuf],
) -> Result<String, GameLaunchError> {
    let mut classpath: Vec<_> = head.iter().rev().cloned().collect();
    let mut seen = std::collections::HashSet::new();
    for lib in &details.libraries {
        if !lib
            .rule_allow(context)
            .map_err(|e| GameLaunchError::InvalidMetadata(e.to_string()))?
        {
            continue;
        }
        let Some(path) = lib
            .classpath_path(&instance.global_dir, &instance.directory)
            .map_err(|e| GameLaunchError::InvalidMetadata(e.to_string()))?
        else {
            continue;
        };
        let key = lib
            .classpath_key()
            .map_err(|e| GameLaunchError::InvalidMetadata(e.to_string()))?;
        if !seen.insert(key) {
            continue;
        }
        if !path.is_file() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("Missing library: {}", path.display()),
            )
            .into());
        }
        classpath.push(path);
    }
    if !instance.jar_path.is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "Minecraft client JAR not found",
        )
        .into());
    }
    classpath.push(instance.jar_path.clone());
    let joined = std::env::join_paths(classpath)
        .map_err(|e| GameLaunchError::InvalidMetadata(e.to_string()))?;
    joined
        .into_string()
        .map_err(|_| GameLaunchError::InvalidMetadata("Classpath is not valid Unicode".into()))
}
