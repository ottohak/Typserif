use std::path::{Path, PathBuf};
use std::time::Duration;

use futures_util::StreamExt;
use object_store::aws::AmazonS3Builder;
use object_store::path::Path as ObjectPath;
use object_store::{ObjectStore, PutPayload};
use reqwest::Url;
use serde::{Deserialize, Serialize};

use super::checked_connector::CheckedConnector;

pub const FILE_PREFIX: &str = "typserif-backup-";
const WEBDAV_TIMEOUT: Duration = Duration::from_secs(300);

#[derive(Serialize, Deserialize, Clone)]
pub struct S3Location {
    pub endpoint: String,
    pub bucket: String,
    pub region: String,
    pub prefix: String,
}

pub struct Credentials {
    pub username: String,
    pub secret: String,
}

fn host_and_port(url: &str) -> Result<String, String> {
    let parsed = Url::parse(url).map_err(|_| "Enter a full address that starts with https://".to_string())?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("The address must start with https://".to_string());
    }
    if parsed.query().is_some() || parsed.fragment().is_some() {
        return Err("The address cannot contain ? or #".to_string());
    }
    let host = parsed.host_str().ok_or("The address has no server name")?;
    let port = parsed.port_or_known_default().ok_or("The address has no port")?;
    Ok(format!("{host}:{port}"))
}

pub fn check_public(url: &str) -> Result<(), String> {
    crate::security::remote_hosts::resolve_remote_host(&host_and_port(url)?).map(|_| ()).map_err(|error| error.to_string())
}

fn s3_store(location: &S3Location, credentials: &Credentials) -> Result<impl ObjectStore, String> {
    check_public(&location.endpoint)?;
    AmazonS3Builder::new()
        .with_http_connector(CheckedConnector)
        .with_endpoint(location.endpoint.trim_end_matches('/'))
        .with_allow_http(location.endpoint.starts_with("http://"))
        .with_bucket_name(&location.bucket)
        .with_region(if location.region.is_empty() { "us-east-1" } else { &location.region })
        .with_access_key_id(&credentials.username)
        .with_secret_access_key(&credentials.secret)
        .build()
        .map_err(|error| error.to_string())
}

fn s3_key(location: &S3Location, file_name: &str) -> String {
    let prefix = location.prefix.trim_matches('/');
    if prefix.is_empty() { file_name.to_string() } else { format!("{prefix}/{file_name}") }
}

pub async fn upload_s3(location: &S3Location, credentials: &Credentials, file_name: &str, data: Vec<u8>, keep: usize) -> Result<(), String> {
    let store = s3_store(location, credentials)?;
    store
        .put(&ObjectPath::from(s3_key(location, file_name)), PutPayload::from(data))
        .await
        .map_err(|error| error.to_string())?;
    let prefix = ObjectPath::from(location.prefix.trim_matches('/'));
    let listing_prefix = if location.prefix.trim_matches('/').is_empty() { None } else { Some(&prefix) };
    let mut names: Vec<ObjectPath> = store
        .list(listing_prefix)
        .filter_map(|entry| async move { entry.ok().map(|meta| meta.location) })
        .filter(|path| {
            let keep_entry = path.filename().is_some_and(|name| name.starts_with(FILE_PREFIX) && name.ends_with(".zip"));
            async move { keep_entry }
        })
        .collect()
        .await;
    names.sort_by_key(|path| path.to_string());
    let surplus = names.len().saturating_sub(keep);
    for path in names.into_iter().take(surplus) {
        let _ = store.delete(&path).await;
    }
    Ok(())
}

/// Root folder for backups that stay on this server. `BACKUP_DIR` moves it, for
/// example to a volume mounted from outside the container.
pub fn local_root() -> PathBuf {
    if let Ok(dir) = std::env::var("BACKUP_DIR") {
        let dir = dir.trim();
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    if Path::new("/data").is_dir() {
        return PathBuf::from("/data/backups");
    }
    PathBuf::from("backups")
}

/// Turns the saved folder name (`""`, `team`, `team/2026`) into a folder inside the
/// backup root. Only plain relative names are accepted, so a backup can never write
/// outside that root.
fn folder_inside(root: &Path, location: &str) -> Result<PathBuf, String> {
    let trimmed = location.trim();
    if trimmed.is_empty() {
        return Ok(root.to_path_buf());
    }
    if trimmed.starts_with('/') || trimmed.starts_with('\\') {
        return Err("Enter a folder name inside the backup folder, without a leading slash".to_string());
    }
    let mut folder = root.to_path_buf();
    for (index, part) in trimmed.split('/').enumerate() {
        if index >= 3 {
            return Err("Use at most three folder names".to_string());
        }
        if part.is_empty() || part == "." || part == ".." {
            return Err("Folder names cannot contain .. or empty parts".to_string());
        }
        if part.chars().count() > 64 || !part.chars().all(|character| character.is_alphanumeric() || matches!(character, '-' | '_' | '.' | ' ')) {
            return Err("Folder names use letters, numbers, dots, dashes, underscores and spaces".to_string());
        }
        folder.push(part);
    }
    Ok(folder)
}

pub fn local_folder(location: &str) -> Result<PathBuf, String> {
    folder_inside(&local_root(), location)
}

/// Writes the archive into a folder on this server and keeps the newest `keep` files.
pub async fn upload_local(location: &str, file_name: &str, data: Vec<u8>, keep: usize) -> Result<(), String> {
    let folder = local_folder(location)?;
    let file_name = file_name.to_string();
    tokio::task::spawn_blocking(move || -> Result<(), String> {
        std::fs::create_dir_all(&folder).map_err(|error| format!("Could not create {}: {error}", folder.display()))?;
        let target = folder.join(&file_name);
        // Write next to the target first, so an interrupted backup leaves no half ZIP behind.
        let partial = folder.join(format!(".{file_name}.part"));
        std::fs::write(&partial, &data).map_err(|error| format!("Could not write {}: {error}", partial.display()))?;
        std::fs::rename(&partial, &target).map_err(|error| {
            let _ = std::fs::remove_file(&partial);
            format!("Could not write {}: {error}", target.display())
        })?;
        let mut names: Vec<String> = std::fs::read_dir(&folder)
            .map_err(|error| format!("Could not read {}: {error}", folder.display()))?
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.file_type().map(|kind| kind.is_file()).unwrap_or(false))
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| name.starts_with(FILE_PREFIX) && name.ends_with(".zip"))
            .collect();
        names.sort();
        let surplus = names.len().saturating_sub(keep);
        for name in names.into_iter().take(surplus) {
            let _ = std::fs::remove_file(folder.join(name));
        }
        Ok(())
    })
    .await
    .map_err(|error| error.to_string())?
}

fn webdav_agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(WEBDAV_TIMEOUT)
        .redirects(0)
        .user_agent("Typserif-Backups")
        .resolver(crate::security::remote_hosts::resolve_remote_host)
        .build()
}

fn folder_url(url: &str) -> String {
    if url.ends_with('/') { url.to_string() } else { format!("{url}/") }
}

fn basic_auth(credentials: &Credentials) -> String {
    use base64::Engine as _;
    format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("{}:{}", credentials.username, credentials.secret)))
}

fn webdav_listing(agent: &ureq::Agent, folder: &str, authorization: &str) -> Vec<String> {
    let Ok(response) = agent.request("PROPFIND", folder).set("Authorization", authorization).set("Depth", "1").call() else {
        return Vec::new();
    };
    let body = response.into_string().unwrap_or_default();
    let mut names = Vec::new();
    for part in body.split("href>").skip(1) {
        let href = part.split('<').next().unwrap_or_default();
        if let Some(name) = href.trim_end_matches('/').rsplit('/').next() {
            if name.starts_with(FILE_PREFIX) && name.ends_with(".zip") && !names.contains(&name.to_string()) {
                names.push(name.to_string());
            }
        }
    }
    names
}

pub async fn upload_webdav(url: &str, credentials: &Credentials, file_name: &str, data: Vec<u8>, keep: usize) -> Result<(), String> {
    check_public(url)?;
    let folder = folder_url(url);
    let authorization = basic_auth(credentials);
    let file_name = file_name.to_string();
    tokio::task::spawn_blocking(move || {
        let agent = webdav_agent();
        agent
            .put(&format!("{folder}{file_name}"))
            .set("Authorization", &authorization)
            .set("Content-Type", "application/zip")
            .send_bytes(&data)
            .map_err(|error| error.to_string())?;
        let mut names = webdav_listing(&agent, &folder, &authorization);
        names.sort();
        let surplus = names.len().saturating_sub(keep);
        for name in names.into_iter().take(surplus) {
            let _ = agent.delete(&format!("{folder}{name}")).set("Authorization", &authorization).call();
        }
        Ok(())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_host_to_check() {
        assert_eq!(host_and_port("https://cloud.example.com/remote.php/dav").unwrap(), "cloud.example.com:443");
        assert_eq!(host_and_port("http://user@10.0.0.1:8080/x").unwrap(), "10.0.0.1:8080");
        assert_eq!(host_and_port("http://[::1]/x").unwrap(), "[::1]:80");
        assert!(host_and_port("cloud.example.com").is_err());
        assert!(host_and_port("ftp://cloud.example.com").is_err());
    }

    #[test]
    fn local_backups_stay_inside_the_backup_folder() {
        let root = Path::new("/backups");
        assert_eq!(folder_inside(root, "").unwrap(), PathBuf::from("/backups"));
        assert_eq!(folder_inside(root, " team ").unwrap(), PathBuf::from("/backups/team"));
        assert_eq!(folder_inside(root, "team/2026 ü").unwrap(), PathBuf::from("/backups/team/2026 ü"));
        assert!(folder_inside(root, "/etc").is_err());
        assert!(folder_inside(root, "../etc").is_err());
        assert!(folder_inside(root, "team/../etc").is_err());
        assert!(folder_inside(root, "team//notes").is_err());
        assert!(folder_inside(root, "a/b/c/d").is_err());
        assert!(folder_inside(root, "team:1").is_err());
        assert!(folder_inside(root, "C:\\temp").is_err());
    }

    #[test]
    fn a_disguised_host_is_refused() {
        assert!(host_and_port("http://10.0.0.1#@8.8.8.8/").is_err());
        assert!(host_and_port("http://10.0.0.1?@8.8.8.8/").is_err());
        assert_eq!(host_and_port("http://10.0.0.1\\@8.8.8.8/").unwrap(), "10.0.0.1:80");
    }
}
