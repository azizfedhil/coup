//! Loads files from the shared `assets/` folder (icons, PNG cards, fonts) at runtime. Embed later (rust-embed) for release.
use anyhow::Result;
use gpui::{AssetSource, SharedString};
use std::{borrow::Cow, path::PathBuf};

pub struct Assets(pub PathBuf);
impl Assets {
    pub fn locate() -> Self {
        Self(std::env::var_os("COUP_ASSETS").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../assets"))))
    }
}
impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match std::fs::read(self.0.join(path)) {
            Ok(b) => Ok(Some(Cow::Owned(b))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(std::fs::read_dir(self.0.join(path))?
            .filter_map(|e| e.ok())
            .map(|e| SharedString::from(format!("{path}/{}", e.file_name().to_string_lossy())))
            .collect())
    }
}
