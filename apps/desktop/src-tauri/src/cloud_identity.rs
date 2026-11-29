use nexohub_core::{
    CoreError, ErrorCode,
    cloud_identity::{self},
};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use tauri::Manager;
static GENERATION: AtomicU64 = AtomicU64::new(0);
static LOGIN_PENDING: AtomicBool = AtomicBool::new(false);
static VAULT_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
fn unavailable() -> CoreError {
    CoreError::new(ErrorCode::PermissionDenied, "CLOUD_DISABLED")
}
fn vault(app: &tauri::AppHandle) -> Result<std::path::PathBuf, CoreError> {
    Ok(app
        .path()
        .app_local_data_dir()
        .map_err(|_| unavailable())?
        .join("cloud-session.dpapi"))
}
#[tauri::command]
pub async fn cloud_identity_sign_in(
    app: tauri::AppHandle,
    method: String,
) -> Result<(), CoreError> {
    if !cloud_identity::IDENTITY_ENABLED {
        return Err(unavailable());
    }
    if LOGIN_PENDING.swap(true, Ordering::AcqRel) {
        return Err(CoreError::new(ErrorCode::ResourceLimit, "AUTH_BUSY"));
    }
    let generation = GENERATION.load(Ordering::Acquire);
    tauri::async_runtime::spawn_blocking(move || {
        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) {
                LOGIN_PENDING.store(false, Ordering::Release);
            }
        }
        let _reset = Reset;
        let login = cloud_identity::NativeLogin::begin()?;
        #[cfg(windows)]
        cloud_identity::open_browser(&login.browser_url(&method)?)?;
        #[cfg(not(windows))]
        {
            let _ = method;
            return Err(unavailable());
        }
        let session = cloud_identity::finish_login(login)?;
        let _lock = VAULT_LOCK.lock().map_err(|_| unavailable())?;
        if GENERATION.load(Ordering::Acquire) != generation {
            return Err(unavailable());
        }
        cloud_identity::SessionVault::new(vault(&app)?).save(&session)
    })
    .await
    .map_err(|_| unavailable())?
}
fn resolve_session_token_with<FLoad, FNeedsRefresh, FRefresh, FSave>(
    load: FLoad,
    needs_refresh: FNeedsRefresh,
    refresh: FRefresh,
    save: FSave,
) -> Result<Option<String>, CoreError>
where
    FLoad: FnOnce() -> Result<Option<cloud_identity::SessionSecrets>, CoreError>,
    FNeedsRefresh: FnOnce(&str) -> bool,
    FRefresh: FnOnce(
        &cloud_identity::SessionSecrets,
    ) -> Result<cloud_identity::SessionSecrets, CoreError>,
    FSave: FnOnce(&cloud_identity::SessionSecrets) -> Result<(), CoreError>,
{
    let (session, generation) = {
        let _lock = VAULT_LOCK.lock().map_err(|_| unavailable())?;
        let generation = GENERATION.load(Ordering::Acquire);
        let Some(session) = load()? else {
            return Ok(None);
        };
        (session, generation)
    };
    if !needs_refresh(&session.id_token) {
        return Ok(Some(session.id_token));
    }
    let refreshed = refresh(&session)?;
    let _lock = VAULT_LOCK.lock().map_err(|_| unavailable())?;
    if GENERATION.load(Ordering::Acquire) != generation {
        return Ok(None);
    }
    save(&refreshed)?;
    Ok(Some(refreshed.id_token))
}

async fn load_or_refresh_token(app: tauri::AppHandle) -> Result<Option<String>, CoreError> {
    if !cloud_identity::IDENTITY_ENABLED {
        return Ok(None);
    }
    tauri::async_runtime::spawn_blocking(move || {
        let path = vault(&app)?;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| unavailable())?
            .as_secs();
        resolve_session_token_with(
            || cloud_identity::SessionVault::new(path.clone()).load(),
            |id_token| cloud_identity::token_needs_refresh(id_token, now),
            cloud_identity::refresh_session,
            |refreshed| cloud_identity::SessionVault::new(path.clone()).save(refreshed),
        )
    })
    .await
    .map_err(|_| unavailable())?
}
#[tauri::command]
pub async fn cloud_identity_sign_out(app: tauri::AppHandle) -> Result<(), CoreError> {
    tauri::async_runtime::spawn_blocking(move || {
        let _lock = VAULT_LOCK.lock().map_err(|_| unavailable())?;
        GENERATION.fetch_add(1, Ordering::AcqRel);
        cloud_identity::SessionVault::new(vault(&app)?).clear()?;
        Ok(())
    })
    .await
    .map_err(|_| unavailable())?
}

/// Nome e foto vêm do token já guardado neste aparelho; nada é enviado ao servidor.
#[tauri::command]
pub async fn cloud_identity_profile(
    app: tauri::AppHandle,
) -> Result<cloud_identity::AccountProfile, CoreError> {
    if !cloud_identity::IDENTITY_ENABLED {
        return Ok(cloud_identity::AccountProfile::default());
    }
    tauri::async_runtime::spawn_blocking(move || {
        // O cofre é lido sob o bloqueio; o download da foto acontece depois, sem segurá-lo.
        let session = {
            let _lock = VAULT_LOCK.lock().map_err(|_| unavailable())?;
            cloud_identity::SessionVault::new(vault(&app)?).load()?
        };
        Ok(session
            .map(|session| cloud_identity::account_profile(&session.id_token))
            .unwrap_or_default())
    })
    .await
    .map_err(|_| unavailable())?
}

#[tauri::command]
pub async fn cloud_account_request(
    app: tauri::AppHandle,
    operation: String,
) -> Result<serde_json::Value, CoreError> {
    let token = if operation == "status" {
        None
    } else {
        load_or_refresh_token(app).await?
    };
    tauri::async_runtime::spawn_blocking(move || {
        cloud_identity::account_request(&operation, token.as_deref())
    })
    .await
    .map_err(|_| unavailable())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use nexohub_core::cloud_identity::SessionSecrets;
    use std::sync::{Arc, Mutex as StdMutex};

    #[test]
    fn load_or_refresh_releases_vault_lock_during_refresh_and_discards_stale_generation() {
        let _test_guard = VAULT_LOCK.lock();
        drop(_test_guard);

        let initial_gen = GENERATION.load(Ordering::Acquire);
        let saved: Arc<StdMutex<Vec<SessionSecrets>>> = Arc::new(StdMutex::new(Vec::new()));
        let saved_clone = Arc::clone(&saved);

        let result = resolve_session_token_with(
            || {
                Ok(Some(SessionSecrets {
                    id_token: "expired".into(),
                    refresh_token: "r1".into(),
                }))
            },
            |_| true,
            |session| {
                // VAULT_LOCK precisa estar liberado durante a chamada de rede.
                assert!(
                    VAULT_LOCK.try_lock().is_ok(),
                    "VAULT_LOCK não deve permanecer preso durante refresh_session"
                );
                // Simula signOut concorrente durante o refresh.
                GENERATION.fetch_add(1, Ordering::AcqRel);
                Ok(SessionSecrets {
                    id_token: "new-id".into(),
                    refresh_token: session.refresh_token.clone(),
                })
            },
            |session| {
                saved_clone.lock().unwrap().push(SessionSecrets {
                    id_token: session.id_token.clone(),
                    refresh_token: session.refresh_token.clone(),
                });
                Ok(())
            },
        )
        .unwrap();

        assert_eq!(result, None);
        assert!(saved.lock().unwrap().is_empty());
        assert!(GENERATION.load(Ordering::Acquire) > initial_gen);

        // Quando a geração não muda durante o refresh, a nova sessão é persistida.
        let saved_ok = resolve_session_token_with(
            || {
                Ok(Some(SessionSecrets {
                    id_token: "expired".into(),
                    refresh_token: "r1".into(),
                }))
            },
            |_| true,
            |_| {
                assert!(VAULT_LOCK.try_lock().is_ok());
                Ok(SessionSecrets {
                    id_token: "fresh-id".into(),
                    refresh_token: "r2".into(),
                })
            },
            |session| {
                saved_clone.lock().unwrap().push(SessionSecrets {
                    id_token: session.id_token.clone(),
                    refresh_token: session.refresh_token.clone(),
                });
                Ok(())
            },
        )
        .unwrap();

        assert_eq!(saved_ok.as_deref(), Some("fresh-id"));
        assert_eq!(saved.lock().unwrap().len(), 1);
        assert_eq!(saved.lock().unwrap()[0].id_token, "fresh-id");
    }
}
