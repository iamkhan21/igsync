use std::time::Duration;
use tauri::AppHandle;
use tauri_plugin_updater::{Update, UpdaterExt};

const REPO: Option<&str> = option_env!("IGSYNC_RELEASE_REPO");
const KEY: Option<&str> = option_env!("IGSYNC_PUBLIC_KEY");

fn trusted_asset(url: &tauri::Url, repo: &str) -> bool {
    url.as_str()
        .starts_with(&format!("https://github.com/{repo}/releases/download/"))
        && url.path().ends_with("-setup.exe")
}

async fn latest(app: &AppHandle) -> Result<Option<Update>, String> {
    let (Some(repo), Some(key)) = (REPO, KEY) else {
        return Err("Updates are disabled in this build".into());
    };
    let endpoint = format!("https://github.com/{repo}/releases/latest/download/latest.json");
    let updater = app
        .updater_builder()
        .pubkey(key.trim())
        .endpoints(vec![endpoint.parse().map_err(|_| "Invalid release URL")?])
        .and_then(|b| b.timeout(Duration::from_secs(90)).build())
        .map_err(|_| "Invalid updater configuration")?;
    let update = updater
        .check()
        .await
        .map_err(|_| "Could not check for updates")?;
    if update
        .as_ref()
        .is_some_and(|u| !trusted_asset(&u.download_url, repo))
    {
        return Err("Unexpected installer location".into());
    }
    Ok(update)
}

#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<Option<serde_json::Value>, String> {
    Ok(latest(&app)
        .await?
        .map(|u| serde_json::json!({ "version": u.version, "notes": u.body })))
}

#[tauri::command]
pub async fn install_update(app: AppHandle, version: String) -> Result<(), String> {
    let _guard = super::EXCLUSIVE
        .try_lock()
        .map_err(|_| "Another operation is in progress")?;
    let update = latest(&app)
        .await?
        .filter(|u| u.version == version)
        .ok_or("Release changed. Check again.")?;
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|_| "Could not download, verify or install the update".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn installer_must_belong_to_release_repo() {
        for (origin, allowed) in [
            ("https://github.com/a/b", true),
            ("http://github.com/a/b", false),
            ("https://github.com/a/c", false),
            ("https://example.org/a/b", false),
        ] {
            let url = format!("{origin}/releases/download/v1/app-setup.exe")
                .parse()
                .unwrap();
            assert_eq!(trusted_asset(&url, "a/b"), allowed);
        }
    }
}
