use crate::managers::model::{ModelInfo, ModelManager, RetiredModel, LANGUAGE_DETECTOR_ID};
use crate::managers::transcription::{ModelStateEvent, TranscriptionManager};
use crate::notices::{self, NoticeSource};
use crate::settings::{get_settings, write_settings, ModelUnloadTimeout};
use log::error;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};

#[tauri::command]
#[specta::specta]
pub async fn get_available_models(
    model_manager: State<'_, Arc<ModelManager>>,
) -> Result<Vec<ModelInfo>, String> {
    Ok(model_manager.get_available_models())
}

#[tauri::command]
#[specta::specta]
pub async fn get_model_info(
    model_manager: State<'_, Arc<ModelManager>>,
    model_id: String,
) -> Result<Option<ModelInfo>, String> {
    Ok(model_manager.get_model_info(&model_id))
}

/// Re-scan local sources (custom models dir + shared HF cache) for models added
/// since launch
#[tauri::command]
#[specta::specta]
pub async fn rescan_local_models(
    model_manager: State<'_, Arc<ModelManager>>,
) -> Result<(), String> {
    let mm = model_manager.inner().clone();
    tokio::task::spawn_blocking(move || mm.rescan_local_models())
        .await
        .map_err(|e| format!("rescan task panicked: {e}"))?
        .map_err(|e| e.to_string())
}

#[tauri::command]
#[specta::specta]
pub async fn download_model(
    app_handle: AppHandle,
    model_manager: State<'_, Arc<ModelManager>>,
    model_id: String,
) -> Result<(), String> {
    let result = model_manager
        .download_model(&model_id)
        .await
        .map_err(|e| e.to_string());

    if let Err(ref error) = result {
        // Log as well as emit: failed downloads have historically been
        // undiagnosable because logs showed nothing (#1579).
        error!("Model download failed for {}: {}", model_id, error);
        let _ = app_handle.emit(
            "model-download-failed",
            serde_json::json!({ "model_id": &model_id, "error": error }),
        );
    }

    result
}

/// Whether the language detector is on disk.
#[tauri::command]
#[specta::specta]
pub fn is_language_detector_downloaded(model_manager: State<'_, Arc<ModelManager>>) -> bool {
    model_manager.language_detector_path().is_some()
}

/// Download the language detector on its own. Progress, completion,
/// cancellation and failure use the model download events under
/// `LANGUAGE_DETECTOR_ID`.
#[tauri::command]
#[specta::specta]
pub async fn download_language_detector(
    app_handle: AppHandle,
    model_manager: State<'_, Arc<ModelManager>>,
) -> Result<(), String> {
    let result = model_manager
        .download_language_detector()
        .await
        .map_err(|e| e.to_string());
    if let Err(ref error) = result {
        error!("Language detector download failed: {}", error);
        let _ = app_handle.emit(
            "model-download-failed",
            serde_json::json!({ "model_id": LANGUAGE_DETECTOR_ID, "error": error }),
        );
    }
    result
}

#[tauri::command]
#[specta::specta]
pub fn get_retired_models(model_manager: State<'_, Arc<ModelManager>>) -> Vec<RetiredModel> {
    model_manager.get_retired_models()
}

#[tauri::command]
#[specta::specta]
pub async fn delete_retired_model(
    model_manager: State<'_, Arc<ModelManager>>,
    model_id: String,
) -> Result<(), String> {
    model_manager.delete_retired_model(&model_id).map_err(|e| {
        error!("Retired model delete failed for {}: {}", model_id, e);
        e.to_string()
    })
}

#[tauri::command]
#[specta::specta]
pub async fn delete_model(
    app_handle: AppHandle,
    model_manager: State<'_, Arc<ModelManager>>,
    transcription_manager: State<'_, Arc<TranscriptionManager>>,
    model_id: String,
) -> Result<(), String> {
    // If deleting the active model, unload it and clear the setting
    let settings = get_settings(&app_handle);
    let deleting_mixed = settings
        .bilingual_models
        .as_ref()
        .and_then(|pair| pair.mixed.as_deref())
        == Some(model_id.as_str());
    if deleting_mixed {
        transcription_manager.ensure_model_unlocked()?;
        let unloading = transcription_manager.unload_mixed_companion();
        tauri::async_runtime::spawn_blocking(move || unloading.wait())
            .await
            .map_err(|e| format!("Failed to unload mixed model: {e}"))?;
    }
    if settings.selected_model == model_id {
        transcription_manager.ensure_model_unlocked()?;
        // Waits for the worker to exit (behind any transcription in progress)
        // before the file is deleted, so keep it off the async workers.
        let tm = Arc::clone(&transcription_manager);
        tauri::async_runtime::spawn_blocking(move || tm.unload_model())
            .await
            .map_err(|e| format!("Failed to unload model: {}", e))?
            .map_err(|e| format!("Failed to unload model: {}", e))?;

        let mut settings = get_settings(&app_handle);
        settings.selected_model = String::new();
        write_settings(&app_handle, settings);
    }

    model_manager.delete_model(&model_id).map_err(|e| {
        // The UI only shows a generic failure message, so the cause has to be logged.
        error!("Model delete failed for {}: {}", model_id, e);
        e.to_string()
    })?;
    if deleting_mixed {
        let mut settings = get_settings(&app_handle);
        if let Some(pair) = &mut settings.bilingual_models {
            if pair.mixed.as_deref() == Some(&model_id) {
                pair.mixed = None;
                write_settings(&app_handle, settings);
            }
        }
    }
    Ok(())
}

/// Shared logic for switching the active model, used by both the Tauri command
/// and the tray menu handler.
///
/// Validates the model, updates the persisted setting, and loads the model
/// unless the unload timeout is set to "Immediately" (in which case the model
/// will be loaded on-demand during the next transcription).
pub fn switch_active_model(app: &AppHandle, model_id: &str) -> Result<(), String> {
    let model_manager = app.state::<Arc<ModelManager>>();
    let transcription_manager = app.state::<Arc<TranscriptionManager>>();
    transcription_manager.ensure_model_unlocked()?;

    // Atomically claim the loading slot — prevents concurrent model loads
    // from tray double-clicks or overlapping commands. The guard resets the
    // flag on drop (including early returns, errors, and panics).
    let _loading_guard = transcription_manager
        .try_start_loading()
        .ok_or_else(|| "Model load already in progress".to_string())?;

    // Check if model exists and is available
    let model_info = model_manager
        .get_model_info(model_id)
        .ok_or_else(|| format!("Model not found: {}", model_id))?;

    if !model_info.is_downloaded {
        return Err(format!("Model not downloaded: {}", model_id));
    }

    let settings = get_settings(app);
    let unload_timeout = settings.model_unload_timeout;
    let old_model = settings.selected_model.clone();

    // Persist the new selection early so the frontend sees the correct model
    // when it reacts to events emitted by load_model.
    let mut settings = settings;
    settings.selected_model = model_id.to_string();

    write_settings(app, settings);

    // Skip eager loading if unload is set to "Immediately" — the model
    // will be loaded on-demand during the next transcription.
    if unload_timeout == ModelUnloadTimeout::Immediately {
        // Notify frontend — load_model won't be called so no events
        // would otherwise be emitted.
        let _ = app.emit(
            "model-state-changed",
            ModelStateEvent {
                event_type: "selection_changed".to_string(),
                model_id: Some(model_id.to_string()),
                model_name: Some(model_info.name.clone()),
                error: None,
            },
        );
        log::info!(
            "Model selection changed to {} (not loading — unload set to Immediately).",
            model_id
        );
        return Ok(());
    }

    // Load the model. On failure, revert the persisted selection.
    if let Err(e) = transcription_manager.load_model(model_id) {
        notices::raise(
            app,
            transcription_manager.model_load_notice(model_id, &e, NoticeSource::Model),
        );
        let mut settings = get_settings(app);
        settings.selected_model = old_model;
        write_settings(app, settings);
        return Err(e.to_string());
    }

    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn set_bilingual_models(
    app: AppHandle,
    models: Option<crate::settings::BilingualModels>,
) -> Result<(), String> {
    let manager = app.state::<Arc<ModelManager>>();
    let transcription = app.state::<Arc<TranscriptionManager>>();
    transcription.ensure_model_unlocked()?;
    if let Some(pair) = &models {
        if pair.english == pair.hindi {
            return Err("Choose two distinct models".into());
        }
        for (id, language) in [(&pair.english, "en"), (&pair.hindi, "hi")] {
            let available = manager.get_model_info(id).is_some_and(|info| {
                info.is_downloaded && info.supported_languages.iter().any(|code| code == language)
            });
            if !available {
                return Err(format!("The selected model for {language} must be downloaded and support that language"));
            }
        }
        if let Some(mixed) = &pair.mixed {
            let available = mixed != &pair.hindi
                && mixed != &pair.english
                && manager.get_model_info(mixed).is_some_and(|info| {
                    info.is_downloaded
                        && ["en", "hi"]
                            .iter()
                            .all(|lang| info.supported_languages.iter().any(|code| code == lang))
                });
            if !available {
                return Err(
                    "Choose a separate downloaded model that supports English and Hindi".into(),
                );
            }
        }
        if get_settings(&app).selected_model != pair.hindi {
            switch_active_model(&app, &pair.hindi)?;
        }
    }
    let mut settings = get_settings(&app);
    settings.bilingual_models = models;
    write_settings(&app, settings);
    transcription.unload_bilingual_companions();
    transcription.reload_model_on_next_use();
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn set_automatic_translation(app: AppHandle, target: crate::settings::AutomaticTranslation) {
    let mut settings = get_settings(&app);
    settings.automatic_translation = target;
    if target != crate::settings::AutomaticTranslation::Off {
        settings.translate_to_english = false;
    }
    write_settings(&app, settings);
}

#[tauri::command]
#[specta::specta]
pub fn set_romanize_hindi(app: AppHandle, enabled: bool) {
    let mut settings = get_settings(&app);
    settings.romanize_hindi = enabled;
    write_settings(&app, settings);
}

#[tauri::command]
#[specta::specta]
pub async fn set_active_model(
    app_handle: AppHandle,
    _model_manager: State<'_, Arc<ModelManager>>,
    _transcription_manager: State<'_, Arc<TranscriptionManager>>,
    model_id: String,
) -> Result<(), String> {
    switch_active_model(&app_handle, &model_id)
}

#[tauri::command]
#[specta::specta]
pub async fn get_current_model(app_handle: AppHandle) -> Result<String, String> {
    let settings = get_settings(&app_handle);
    Ok(settings.selected_model)
}

#[tauri::command]
#[specta::specta]
pub async fn get_transcription_model_status(
    transcription_manager: State<'_, Arc<TranscriptionManager>>,
) -> Result<Option<String>, String> {
    Ok(transcription_manager.get_current_model())
}

#[tauri::command]
#[specta::specta]
pub async fn is_model_loading(
    transcription_manager: State<'_, Arc<TranscriptionManager>>,
) -> Result<bool, String> {
    // Check if transcription manager has a loaded model
    let current_model = transcription_manager.get_current_model();
    Ok(current_model.is_none())
}

#[tauri::command]
#[specta::specta]
pub async fn cancel_download(
    model_manager: State<'_, Arc<ModelManager>>,
    model_id: String,
) -> Result<(), String> {
    model_manager
        .cancel_download(&model_id)
        .map_err(|e| e.to_string())
}
