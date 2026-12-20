//! Settings file on disk.

use std::env;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

use crate::win::APP_NAME;

/// `%LOCALAPPDATA%\RustKeyboard\config.txt`
fn config_path() -> io::Result<PathBuf> {
    let base = env::var_os("LOCALAPPDATA")
        .ok_or_else(|| io::Error::new(ErrorKind::NotFound, "LOCALAPPDATA is not set"))?;
    Ok(PathBuf::from(base).join(APP_NAME).join("config.txt"))
}

/// None if there are no settings yet.
pub fn load() -> io::Result<Option<String>> {
    read(&config_path()?)
}

pub fn save(text: &str) -> io::Result<()> {
    replace(&config_path()?, text)
}

/// None if the file does not exist.
fn read(path: &Path) -> io::Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Writes a temporary file first, so a failure cannot damage the old one.
fn replace(path: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let temporary = path.with_extension("tmp");
    let mut file = File::create(&temporary)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    drop(file);
    fs::rename(temporary, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replace_and_read() {
        let folder = env::temp_dir().join(format!("rustkeyboard-test-{}", std::process::id()));
        let path = folder.join("config.txt");
        assert_eq!(read(&path).unwrap(), None);
        replace(&path, "one").unwrap();
        replace(&path, "two").unwrap();
        assert_eq!(read(&path).unwrap().as_deref(), Some("two"));
        assert!(!path.with_extension("tmp").exists());
        fs::remove_file(path).unwrap();
        fs::remove_dir(folder).unwrap();
    }
}
