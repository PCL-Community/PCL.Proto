//! macOS compatibility patches for legacy JNA and ARM64 LWJGL libraries.

use crate::minecraft::{
    launch::resources,
    version::{McRuleContext, McVersion},
};

pub(crate) fn patch_macos_jna(
    details: &mut McVersion,
    context: &McRuleContext,
) -> anyhow::Result<()> {
    if context.os != "osx" {
        return Ok(());
    }
    // JNA through 5.12 can abort when macOS returns a long dlopen error.
    let mut indices = Vec::new();
    for (index, library) in details.libraries.iter().enumerate() {
        if !library.rule_allow(context)? {
            continue;
        }
        let parts: Vec<_> = library.name.split(':').collect();
        if let ["net.java.dev.jna", name @ ("jna" | "jna-platform"), version] = parts.as_slice() {
            let Ok(version) = version
                .split('.')
                .map(str::parse::<u32>)
                .collect::<Result<Vec<_>, _>>()
            else {
                return Ok(());
            };
            if version.first() != Some(&5) || version.get(1).copied().unwrap_or(0) >= 13 {
                return Ok(());
            }
            indices.push((index, *name == "jna"));
        }
    }
    if indices.len() != 2
        || !indices.iter().any(|(_, core)| *core)
        || !indices.iter().any(|(_, core)| !*core)
    {
        return Ok(());
    }
    for (index, core) in indices {
        let name = if core { "jna" } else { "jna-platform" };
        let (sha1, size) = if name == "jna" {
            ("33d12735bef894440780fce64f9758d420c7bae2", 2002589)
        } else {
            ("a4934c44d25a9d8c2ddf4203affd20330cb3426f", 1378617)
        };
        let path = format!("net/java/dev/jna/{name}/5.17.0/{name}-5.17.0.jar");
        let library = &mut details.libraries[index];
        library.name = format!("net.java.dev.jna:{name}:5.17.0");
        library.url = None;
        library.sha1 = None;
        library.size = None;
        library.hint = None;
        library
            .downloads
            .get_or_insert_with(Default::default)
            .artifact = Some(crate::minecraft::version::DownloadFile {
            url: format!("https://libraries.minecraft.net/{path}"),
            path: Some(path),
            sha1: sha1.into(),
            size,
        });
    }
    Ok(())
}

pub(crate) fn patch_macos_arm_libraries(
    details: &mut McVersion,
    context: &McRuleContext,
    mapping: Option<&str>,
) -> anyhow::Result<()> {
    if context.os != "osx"
        || context.arch != "aarch64"
        || !details.libraries.iter().any(|library| {
            matches!(
                library.name.as_str(),
                "org.lwjgl:lwjgl:3.1.6"
                    | "org.lwjgl:lwjgl:3.2.1"
                    | "org.lwjgl.lwjgl:lwjgl-platform:2.9.1"
                    | "org.lwjgl.lwjgl:lwjgl-platform:2.9.1-nightly-20130708-debug3"
                    | "org.lwjgl.lwjgl:lwjgl-platform:2.9.2-nightly-20140822"
            )
        })
    {
        return Ok(());
    }
    // Library coordinates and checksums follow HMCL's macos-arm64 native mappings.
    let replacements: std::collections::HashMap<
        String,
        Option<crate::minecraft::version::McLibrary>,
    > = serde_json::from_str(mapping.ok_or_else(|| {
        anyhow::anyhow!(
            "The host must provide {}",
            resources::MACOS_ARM_LIBRARIES_NAME
        )
    })?)?;
    let mut libraries = Vec::new();
    for library in &details.libraries {
        if !library.rule_allow(context)? {
            libraries.push(library.clone());
            continue;
        }
        let artifact = replacements.get(&library.name);
        let native = library
            .natives
            .contains_key(&context.os)
            .then(|| replacements.get(&format!("{}:natives", library.name)))
            .flatten();
        if artifact.is_none() && native.is_none() {
            libraries.push(library.clone());
            continue;
        }
        let mut original = library.clone();
        if let Some(replacement) = artifact {
            if let Some(replacement) = replacement {
                libraries.push(replacement.clone());
            }
            if let Some(downloads) = &mut original.downloads {
                downloads.artifact = None;
            }
        }
        if let Some(replacement) = native {
            if let Some(replacement) = replacement {
                libraries.push(replacement.clone());
            }
            original.natives.clear();
            if let Some(downloads) = &mut original.downloads {
                downloads.classifiers.clear();
            }
        }
        if (artifact.is_none()
            && (original
                .downloads
                .as_ref()
                .is_some_and(|d| d.artifact.is_some())
                || (original.downloads.is_none() && library.natives.is_empty())))
            || !original.natives.is_empty()
        {
            libraries.push(original);
        }
    }
    details.libraries = libraries;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const MAPPING: &str = r#"{
        "org.lwjgl:lwjgl:3.2.1": {
            "name": "org.lwjgl:lwjgl:3.3.1",
            "downloads": {"artifact": {"sha1": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "size": 1, "url": "https://example.org/lwjgl.jar"}}
        },
        "org.lwjgl:lwjgl:3.2.1:natives": {
            "name": "org.lwjgl:lwjgl:3.3.1:natives-macos-arm64",
            "downloads": {"classifiers": {"natives-macos-arm64": {"sha1": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb", "size": 1, "url": "https://example.org/natives.jar"}}}
        },
        "org.lwjgl.lwjgl:lwjgl-platform:2.9.1:natives": {
            "name": "org.glavo.hmcl:lwjgl2-natives:2.9.3-rc1",
            "downloads": {"classifiers": {"natives-osx": {"sha1": "cccccccccccccccccccccccccccccccccccccccc", "size": 1, "url": "https://example.org/lwjgl2.jar"}}}
        },
        "net.java.jinput:jinput-platform:2.0.5": null,
        "net.java.jinput:jinput-platform:2.0.5:natives": null
    }"#;

    #[test]
    fn patches_legacy_libraries_only_for_arm_java() {
        let mut details: McVersion = serde_json::from_value(json!({
            "id":"test", "type":"release", "assets":"test", "mainClass":"Main",
            "downloads":{"client":{}}, "assetIndex":{"id":"test", "sha1":"", "size":1, "url":""},
            "libraries":[
                {"name":"org.lwjgl:lwjgl:3.2.1", "natives":{"osx":"natives-macos"}, "downloads":{"artifact":{}, "classifiers":{"natives-macos":{}}}},
                {"name":"org.lwjgl.lwjgl:lwjgl-platform:2.9.1", "natives":{"osx":"natives-osx"}, "downloads":{"classifiers":{"natives-osx":{}}}},
                {"name":"net.java.jinput:jinput-platform:2.0.5", "natives":{"osx":"natives-osx"}, "downloads":{"classifiers":{"natives-osx":{}}}}
            ]
        })).unwrap();
        let mut context = McRuleContext {
            os: "osx".into(),
            arch: "x86_64".into(),
            version: String::new(),
            features: Default::default(),
        };
        patch_macos_arm_libraries(&mut details, &context, Some(MAPPING)).unwrap();
        assert_eq!(details.libraries[0].name, "org.lwjgl:lwjgl:3.2.1");
        context.arch = "aarch64".into();
        patch_macos_arm_libraries(&mut details, &context, Some(MAPPING)).unwrap();
        let names: Vec<_> = details
            .libraries
            .iter()
            .map(|lib| lib.name.as_str())
            .collect();
        assert_eq!(
            names,
            [
                "org.lwjgl:lwjgl:3.3.1",
                "org.lwjgl:lwjgl:3.3.1:natives-macos-arm64",
                "org.glavo.hmcl:lwjgl2-natives:2.9.3-rc1"
            ]
        );
        for library in &details.libraries {
            if let Some(downloads) = &library.downloads {
                for info in downloads
                    .artifact
                    .iter()
                    .chain(downloads.classifiers.values())
                {
                    info.validate().unwrap();
                }
            }
        }
        patch_macos_arm_libraries(&mut details, &context, Some(MAPPING)).unwrap();
        assert_eq!(details.libraries.len(), 3);
    }
}
