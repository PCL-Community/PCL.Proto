//! Helpers for reading and updating Minecraft's `options.txt`.

use std::{
    fs,
    io::{self, Write},
    path::Path,
};

/// Atomically set or insert a `key:value` line in `<game_directory>/options.txt`,
/// preserving all other existing options.
pub fn set_option(game_directory: &Path, key: &str, value: &str) -> io::Result<()> {
    fs::create_dir_all(game_directory)?;
    let path = game_directory.join("options.txt");
    let mut lines = match fs::read_to_string(&path) {
        Ok(content) => content.lines().map(str::to_owned).collect::<Vec<_>>(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(error) => return Err(error),
    };
    let prefix = format!("{key}:");
    lines.retain(|line| !line.starts_with(&prefix));
    lines.push(format!("{prefix}{value}"));
    let mut temp = tempfile::NamedTempFile::new_in(game_directory)?;
    temp.write_all((lines.join("\n") + "\n").as_bytes())?;
    temp.persist(&path).map_err(|error| error.error)?;
    Ok(())
}
