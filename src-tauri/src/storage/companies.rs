use crate::storage::app_data_dir;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tauri::AppHandle;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResearchSource {
    pub title: String,
    pub url: String,
    pub fetched: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompanyBriefing {
    pub id: String,
    pub company_name: String,
    pub target_role: String,
    pub company_url: Option<String>,
    pub job_description: Option<String>,
    pub language: String,
    pub briefing_markdown: String,
    pub sources: Vec<ResearchSource>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CompanyResearchStore {
    pub active_id: Option<String>,
    pub briefings: Vec<CompanyBriefing>,
}

fn companies_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app_data_dir(app)?.join("company_research.json"))
}

pub fn load_company_store(app: &AppHandle) -> Result<CompanyResearchStore, String> {
    let path = companies_path(app)?;
    if !path.exists() {
        return Ok(CompanyResearchStore::default());
    }
    let raw = fs::read_to_string(&path)
        .map_err(|e| format!("Failed to read company research store: {e}"))?;
    let store: CompanyResearchStore = serde_json::from_str(&raw).unwrap_or_default();
    Ok(store)
}

pub fn save_company_store(app: &AppHandle, store: &CompanyResearchStore) -> Result<(), String> {
    let path = companies_path(app)?;
    let serialized = serde_json::to_string_pretty(store)
        .map_err(|e| format!("Failed to serialize company research store: {e}"))?;
    fs::write(&path, serialized)
        .map_err(|e| format!("Failed to write company research store: {e}"))?;
    Ok(())
}

pub fn add_and_activate_briefing(
    app: &AppHandle,
    company_name: String,
    target_role: String,
    company_url: Option<String>,
    job_description: Option<String>,
    language: String,
    briefing_markdown: String,
    sources: Vec<ResearchSource>,
) -> Result<(CompanyBriefing, CompanyResearchStore), String> {
    let mut store = load_company_store(app)?;
    let now = Utc::now().to_rfc3339();
    let id = Uuid::new_v4().to_string();

    let briefing = CompanyBriefing {
        id: id.clone(),
        company_name,
        target_role,
        company_url,
        job_description,
        language,
        briefing_markdown,
        sources,
        created_at: now.clone(),
        updated_at: now,
    };

    store.briefings.insert(0, briefing.clone());
    store.active_id = Some(id);
    save_company_store(app, &store)?;
    Ok((briefing, store))
}

pub fn update_briefing_markdown(
    app: &AppHandle,
    id: &str,
    company_name: String,
    target_role: String,
    briefing_markdown: String,
) -> Result<CompanyResearchStore, String> {
    let mut store = load_company_store(app)?;
    let target = store
        .briefings
        .iter_mut()
        .find(|b| b.id == id)
        .ok_or_else(|| "Briefing not found.".to_string())?;

    target.company_name = company_name;
    target.target_role = target_role;
    target.briefing_markdown = briefing_markdown;
    target.updated_at = Utc::now().to_rfc3339();

    save_company_store(app, &store)?;
    Ok(store)
}

pub fn set_active_briefing(
    app: &AppHandle,
    id: Option<String>,
) -> Result<CompanyResearchStore, String> {
    let mut store = load_company_store(app)?;
    if let Some(ref target_id) = id {
        if !store.briefings.iter().any(|b| &b.id == target_id) {
            return Err("Selected briefing does not exist.".into());
        }
    }
    store.active_id = id;
    save_company_store(app, &store)?;
    Ok(store)
}

pub fn delete_briefing(app: &AppHandle, id: &str) -> Result<CompanyResearchStore, String> {
    let mut store = load_company_store(app)?;
    store.briefings.retain(|b| b.id != id);
    if store.active_id.as_deref() == Some(id) {
        store.active_id = store.briefings.first().map(|b| b.id.clone());
    }
    save_company_store(app, &store)?;
    Ok(store)
}
