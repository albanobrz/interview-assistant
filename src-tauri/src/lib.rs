pub mod ai;
pub mod audio;
pub mod commands;
pub mod interview;
pub mod research;
pub mod storage;

use commands::WindowModeState;
use interview::InterviewManager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(WindowModeState::default())
        .manage(InterviewManager::default())
        .invoke_handler(tauri::generate_handler![
            commands::get_provider_catalog,
            commands::load_ai_config,
            commands::save_ai_config,
            commands::clear_provider_api_key,
            commands::list_provider_models,
            commands::test_ai_connection,
            commands::set_compact_mode,
            commands::get_compact_mode,
            commands::load_career_profile,
            commands::save_career_profile,
            commands::get_default_career_template,
            commands::extract_pdf_text,
            commands::organize_career_with_ai,
            commands::load_company_research,
            commands::generate_company_research,
            commands::update_company_briefing,
            commands::set_active_company_briefing,
            commands::delete_company_briefing,
            commands::list_audio_devices,
            commands::start_audio_test,
            commands::stop_audio_test,
            commands::start_interview_session,
            commands::pause_interview_session,
            commands::stop_interview_session,
            commands::update_interview_preferences,
            commands::ask_manual_interview_question,
            commands::trigger_interview_answer_now,
            commands::refine_interview_answer,
            commands::save_stt_config,
            commands::list_whisper_models,
            commands::download_whisper_model,
            commands::delete_whisper_model,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Interview Helper");
}
