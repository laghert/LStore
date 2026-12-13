pub mod curated;
pub mod flathub;

use crate::models::{AppDetails, AppSummary};

/// Wyszukiwanie we wszystkich aktywnych źródłach. Dziś jedyne źródło to
/// Flathub; funkcja pozostaje ogólnym punktem wejścia dla przyszłych źródeł.
pub fn search_unified(query: &str, arm64_only: bool) -> Result<Vec<AppSummary>, String> {
    let query_trimmed = query.trim();
    if query_trimmed.is_empty() {
        return Ok(curated::get_curated_today());
    }

    let mut results = flathub::search_flathub(query_trimmed)?;

    if arm64_only {
        results.retain(|app| app.supports_arm64);
    }

    Ok(results)
}

pub fn fetch_details(summary: &AppSummary) -> Result<AppDetails, String> {
    flathub::fetch_flathub_details(&summary.id, Some(summary.clone()))
}
