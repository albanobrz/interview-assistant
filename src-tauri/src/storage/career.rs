use crate::storage::app_data_dir;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tauri::AppHandle;

pub const DEFAULT_CAREER_TEMPLATE: &str = r#"# Career Profile

> Fill in as many real details, numbers, and stories as you can. During live interviews, your AI assistant uses this file as its single source of truth so it never invents experience you don't have.

## Professional Summary
- **Headline / Current Role:** [e.g., Senior Full-Stack Engineer / Product Manager / UX Designer]
- **Years of Experience:** [e.g., 5+ years]
- **Core Strengths:** [e.g., scalable backend APIs, cross-functional leadership, cloud architecture]
- **Career Goal / What I'm Looking For:** [e.g., high-impact product team solving complex technical challenges]

---

## Work Experience

### [Role Title] — [Company Name] ([Start Year] – [End Year or Present])
- **Context:** [Brief description of the product, team size, and your scope]
- **Key Achievements & Metrics:**
  - [e.g., Reduced API p95 latency by 45% by redesigning caching and database indexes]
  - [e.g., Led a migration used by 200k+ monthly active users with zero downtime]
- **Technologies / Tools Used:** [e.g., TypeScript, React, Node.js, PostgreSQL, AWS]

### [Previous Role Title] — [Company Name] ([Start Year] – [End Year])
- **Context:** [What you owned and who you collaborated with]
- **Key Achievements & Metrics:**
  - [Concrete result with numbers whenever possible]
- **Technologies / Tools Used:** [List relevant tools, frameworks, or methodologies]

---

## Key Projects & Portfolio Highlights
- **[Project Name]:** [What problem it solved, your exact role, technical/business decisions, and outcome]

---

## Behavioral Stories (STAR Format)

### Biggest Technical or Complex Challenge
- **Situation:** [Context]
- **Task:** [What you needed to achieve]
- **Action:** [Specific steps YOU took and trade-offs you evaluated]
- **Result:** [Measurable outcome and what you learned]

### Conflict Resolution / Difficult Stakeholder
- **Situation:** [Disagreement or alignment challenge]
- **Task:** [Goal]
- **Action:** [How you communicated, listened, and aligned the team]
- **Result:** [Final outcome]

### Mistake & Lesson Learned
- **Situation:** [Something that went wrong]
- **Action:** [How you took ownership, mitigated the impact, and prevented recurrence]
- **Result:** [Process improvement or growth takeaway]

---

## Skills & Tools
- **Primary Skills:** [Core hard skills]
- **Secondary / Familiar With:** [Adjacent tools or domains]
- **Soft Skills & Leadership:** [Mentoring, stakeholder management, agile delivery, etc.]

---

## Education, Certifications & Languages
- **Education:** [Degree, Institution, Year]
- **Certifications:** [Optional]
- **Languages:** [e.g., Portuguese (Native), English (Fluent)]
"#;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CareerProfile {
    pub content: String,
    pub raw_notes: String,
    pub is_customized: bool,
    pub updated_at: Option<String>,
}

impl Default for CareerProfile {
    fn default() -> Self {
        Self {
            content: DEFAULT_CAREER_TEMPLATE.to_string(),
            raw_notes: String::new(),
            is_customized: false,
            updated_at: None,
        }
    }
}

fn career_json_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app_data_dir(app)?.join("career_profile.json"))
}

fn career_markdown_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app_data_dir(app)?.join("career_summary.md"))
}

pub fn load_career_profile(app: &AppHandle) -> Result<CareerProfile, String> {
    let path = career_json_path(app)?;
    if !path.exists() {
        return Ok(CareerProfile::default());
    }
    let raw = fs::read_to_string(&path)
        .map_err(|e| format!("Failed to read career profile: {e}"))?;
    let profile: CareerProfile = serde_json::from_str(&raw).unwrap_or_default();
    Ok(profile)
}

pub fn save_career_profile(
    app: &AppHandle,
    content: String,
    raw_notes: String,
) -> Result<CareerProfile, String> {
    let trimmed = content.trim();
    let is_customized =
        !trimmed.is_empty() && trimmed != DEFAULT_CAREER_TEMPLATE.trim();

    let profile = CareerProfile {
        content,
        raw_notes,
        is_customized,
        updated_at: Some(Utc::now().to_rfc3339()),
    };

    let json_path = career_json_path(app)?;
    let serialized = serde_json::to_string_pretty(&profile)
        .map_err(|e| format!("Failed to serialize career profile: {e}"))?;
    fs::write(&json_path, serialized)
        .map_err(|e| format!("Failed to write career profile: {e}"))?;

    // Also save a clean standalone Markdown copy for easy AI/human inspection
    let md_path = career_markdown_path(app)?;
    let _ = fs::write(&md_path, &profile.content);

    Ok(profile)
}

pub fn extract_text_from_pdf_bytes(bytes: &[u8]) -> Result<String, String> {
    if bytes.is_empty() {
        return Err("The uploaded PDF file is empty.".into());
    }
    let extracted = pdf_extract::extract_text_from_mem(bytes)
        .map_err(|e| format!("Could not read text from this PDF (it may be scanned or image-only): {e}"))?;

    let cleaned = normalize_extracted_text(&extracted);
    if cleaned.is_empty() {
        return Err(
            "No readable text was found in this PDF. Try pasting your resume text or exporting a text-based PDF."
                .into(),
        );
    }
    Ok(cleaned)
}

fn normalize_extracted_text(raw: &str) -> String {
    let mut lines: Vec<&str> = Vec::new();
    let mut empty_run = 0usize;
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            empty_run += 1;
            if empty_run <= 1 && !lines.is_empty() {
                lines.push("");
            }
        } else {
            empty_run = 0;
            lines.push(trimmed);
        }
    }
    lines.join("\n").trim().to_string()
}

pub fn build_career_organizer_prompt(language: &str) -> String {
    format!(
        "You are an expert career coach and technical recruiter helping a candidate structure their career history into a clean, AI-ready Markdown knowledge base for job interviews.\n\
        \n\
        CRITICAL RULES:\n\
        1. NEVER invent, exaggerate, or fabricate roles, companies, dates, metrics, or skills that are not in the candidate's input.\n\
        2. Preserve EVERY specific detail, metric, project name, technology, and concrete story the candidate shared.\n\
        3. Write the entire output in {language}.\n\
        4. Organize the output using clean Markdown with these sections (omit or mark '[To be filled]' only if truly absent):\n\
           - `# Career Profile`\n\
           - `## Professional Summary`\n\
           - `## Work Experience` (chronological, most recent first, with Context, Key Achievements & Metrics, Technologies/Tools)\n\
           - `## Key Projects & Highlights`\n\
           - `## Behavioral Stories (STAR Format)` (extract any challenges, conflicts, leadership moments, or lessons mentioned into Situation / Task / Action / Result)\n\
           - `## Skills & Tools`\n\
           - `## Education, Certifications & Languages`\n\
        5. Make it scannable, concise yet rich in facts, so an AI assistant can retrieve exact talking points in milliseconds during a live interview.\n\
        6. Return ONLY the structured Markdown document (no preamble or code fences around the entire output)."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_excessive_blank_lines() {
        let input = "  Hello  \n\n\n\n  World \n  ";
        assert_eq!(normalize_extracted_text(input), "Hello\n\nWorld");
    }

    #[test]
    fn default_template_is_non_empty() {
        let profile = CareerProfile::default();
        assert!(!profile.is_customized);
        assert!(profile.content.contains("STAR Format"));
    }
}
