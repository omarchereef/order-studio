//! New versions, from the releases on GitHub: the installer is downloaded, checked, and run silently.
//! It replaces the files of the app and starts it again.
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::fail::Res;

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
const LATEST: &str = "https://api.github.com/repos/omarchereef/order-studio/releases/latest";
pub const PAGE: &str = "https://github.com/omarchereef/order-studio/releases";

/// The latest release.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    pub notes: String,
    pub page: String,
    /// The installer: its name, address, size and SHA-256
    name: String,
    url: String,
    size: u64,
    sha256: String,
}

impl Release {
    fn read(r: &Value) -> Option<Self> {
        let text = |v: &Value| v.as_str().unwrap_or("").to_owned();
        let version = text(&r["tag_name"]).trim_start_matches(['v', 'V']).to_owned();
        let installers = r["assets"].as_array()?.iter().filter(|a| {
            let name = text(&a["name"]).to_lowercase();
            name.contains("setup") && name.ends_with(".exe")
        });
        // the one with its version in its name, rather than the one with a fixed name
        let a = installers.max_by_key(|a| text(&a["name"]).contains(&version))?;
        Some(Self {
            notes: text(&r["body"]),
            page: text(&r["html_url"]),
            name: text(&a["name"]),
            url: text(&a["browser_download_url"]),
            size: a["size"].as_u64().unwrap_or(0),
            sha256: text(&a["digest"]).trim_start_matches("sha256:").to_owned(),
            version,
        })
    }

    pub fn is_new(&self) -> bool {
        numbers(&self.version) > numbers(CURRENT)
    }
}

/// `3.10.2` → `[3, 10, 2]`
fn numbers(version: &str) -> [u32; 3] {
    let mut parts = version.split(['.', '-']).map(|p| p.parse().unwrap_or(0));
    std::array::from_fn(|_| parts.next().unwrap_or(0))
}

fn agent() -> ureq::Agent {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    // the encryption and the certificates of Windows
    let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build();
    ureq::Agent::config_builder().tls_config(tls).user_agent("OrderStudio").timeout_connect(Some(Duration::from_secs(20))).build().into()
}

/// The latest release that has an installer.
pub fn latest() -> Res<Option<Release>> {
    let answer = agent().get(LATEST).header("Accept", "application/vnd.github+json").call();
    let mut body = match answer {
        Err(ureq::Error::StatusCode(404)) => return Ok(None),
        other => other.map_err(|e| format!("GitHub: {e}"))?.into_body(),
    };
    let text = body.read_to_string().map_err(|e| e.to_string())?;
    Ok(Release::read(&serde_json::from_str(&text).map_err(|e| e.to_string())?))
}

/// Download the installer; `progress` gets the percentage. A file that is not the published one is refused.
pub fn download(release: &Release, mut progress: impl FnMut(u8)) -> Res<PathBuf> {
    let mut from = agent().get(&release.url).call().map_err(|e| format!("Download failed: {e}"))?.into_body().into_reader();
    let name = Path::new(&release.name).file_name().ok_or("Download failed")?;
    let file = std::env::temp_dir().join(name);
    let mut to = std::fs::File::create(&file)?;
    let (mut hash, mut got, mut shown) = (Sha256::new(), 0u64, 0);
    let mut chunk = vec![0; 64 * 1024];
    loop {
        let n = from.read(&mut chunk)?;
        if n == 0 { break; }
        to.write_all(&chunk[..n])?;
        hash.update(&chunk[..n]);
        got += n as u64;
        let percent = (got * 100 / release.size.max(got)) as u8;
        if percent != shown { shown = percent; progress(percent); }
    }
    let hash: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if got != release.size || (!release.sha256.is_empty() && hash != release.sha256) {
        drop(to);
        let _ = std::fs::remove_file(&file);
        return Err("Download failed: the file is not complete. Try again.".into());
    }
    Ok(file)
}

/// Start the installer. The app has to close right after.
pub fn install(installer: &Path) -> Res<()> {
    std::process::Command::new(installer).arg("/S").spawn()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_a_release() {
        let asset = |name: &str| json!({ "name": name, "browser_download_url": format!("https://x/{name}"), "size": 5, "digest": "sha256:ab" });
        let r = Release::read(&json!({ "tag_name": "v3.10.0", "body": "Notes", "assets": [asset("OrderStudio-Portable-x64.zip"), asset("OrderStudio-Setup-3.10.0-x64.exe"), asset("OrderStudio-Setup-x64.exe")] })).unwrap();
        assert_eq!((r.version.as_str(), r.name.as_str(), r.sha256.as_str()), ("3.10.0", "OrderStudio-Setup-3.10.0-x64.exe", "ab"));
        assert!(r.is_new());
        assert!(Release::read(&json!({ "tag_name": "v9.0.0", "assets": [] })).is_none());
    }

    #[test]
    fn compares_versions_as_numbers() {
        assert!(numbers("3.10.0") > numbers("3.9.9"));
        assert!(numbers("3.0") == numbers("3.0.0"));
        assert!(numbers("2.3.1") < numbers("3.0.0"));
    }

    /// Needs the internet: `cargo test -- --ignored`
    #[test]
    #[ignore]
    fn downloads_the_published_installer() {
        let release = latest().unwrap().unwrap();
        let file = download(&release, |_| {}).unwrap();
        assert_eq!(std::fs::metadata(&file).unwrap().len(), release.size);
        assert!(download(&Release { sha256: "00".into(), ..release }, |_| {}).is_err());
        assert!(!file.exists());
    }
}
