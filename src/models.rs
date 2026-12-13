use serde::{Deserialize, Serialize};

// Ogólny model "źródła" oprogramowania. Dziś w praktyce używamy wyłącznie
// Flatpaka (Flathub), ale enum pozostaje punktem rozszerzenia dla
// przyszłych źródeł (np. repozytoria dystrybucji).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Platform {
    Flatpak,
}

impl Platform {
    pub fn badge_name(&self) -> &'static str {
        match self {
            Platform::Flatpak => "FLATPAK",
        }
    }

    pub fn css_class(&self) -> &'static str {
        match self {
            Platform::Flatpak => "badge-flatpak",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSummary {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub developer: String,
    pub icon_url: String,
    pub platform: Platform,
    pub rating: Option<f32>,
    pub rating_count: Option<String>,
    pub installs_display: Option<String>,
    pub supports_arm64: bool,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub verified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Review {
    pub author: String,
    pub avatar_url: Option<String>,
    pub rating: u8,
    pub date: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionBadge {
    pub icon_name: String,
    pub title: String,
    pub subtitle: String,
    pub is_safe: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppDetails {
    pub summary: AppSummary,
    pub description: String,
    pub version: Option<String>,
    pub release_date: Option<String>,
    pub release_notes: Option<String>,
    pub license: Option<String>,
    pub category: Option<String>,
    pub age_rating: Option<String>,
    pub screenshots: Vec<String>,
    pub reviews: Vec<Review>,
    #[serde(default)]
    pub permissions: Vec<PermissionBadge>,
    #[serde(default)]
    pub download_size: Option<String>,
    #[serde(default)]
    pub installed_size: Option<String>,
    #[serde(default)]
    pub homepage_url: Option<String>,
    #[serde(default)]
    pub bugtracker_url: Option<String>,
    #[serde(default)]
    pub donation_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingUpdate {
    pub id: String,
    pub name: String,
    pub new_version: String,
    pub download_size: String,
    pub platform: Platform,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledApp {
    pub id: String,
    pub name: String,
    pub version: String,
    pub size: String,
    pub platform: Platform,
}

/// Jedno zdarzenie z wątku instalatora. `task_id` spina zdarzenie
/// z zadaniem w kolejce instalacji (QueueTask w main.rs).
#[derive(Debug, Clone)]
pub struct InstallProgress {
    pub task_id: u64,
    pub app_id: String,
    pub app_name: String,
    #[allow(dead_code)] // utrzymane dla przyszłych źródeł w modelu zdarzeń
    pub platform: Platform,
    pub icon_url: Option<String>,
    pub fraction: f64, // 0.0 to 1.0
    pub status_text: String,
    pub is_finished: bool,
    pub error: Option<String>,
}

// ============================================================================
// ZARZĄDZANIE ULUBIONYMI APLIKACJAMI (~/.config/lstore/favorites.json)
// ============================================================================
use std::sync::{LazyLock, Mutex};

static FAVORITES_CACHE: LazyLock<Mutex<Vec<AppSummary>>> = LazyLock::new(|| {
    let path = favorites_file_path();
    let list = if let Ok(data) = std::fs::read_to_string(&path) {
        serde_json::from_str::<Vec<AppSummary>>(&data).unwrap_or_default()
    } else {
        Vec::new()
    };
    Mutex::new(list)
});
static SEARCH_HISTORY_CACHE: LazyLock<Mutex<Vec<String>>> = LazyLock::new(|| {
    let path = search_history_path();
    let list = if let Ok(data) = std::fs::read_to_string(&path) {
        serde_json::from_str::<Vec<String>>(&data).unwrap_or_default()
    } else {
        Vec::new()
    };
    Mutex::new(list)
});

fn favorites_file_path() -> std::path::PathBuf {
    let mut path = glib::user_config_dir();
    path.push("lstore");
    let _ = std::fs::create_dir_all(&path);
    path.push("favorites.json");
    path
}

fn get_favorites_mutex() -> &'static Mutex<Vec<AppSummary>> {
    &FAVORITES_CACHE
}

fn save_favorites_list(list: &[AppSummary]) {
    let path = favorites_file_path();
    if let Ok(json) = serde_json::to_string_pretty(list) {
        let _ = std::fs::write(path, json);
    }
}

pub fn is_favorite(app_id: &str) -> bool {
    if let Ok(guard) = get_favorites_mutex().lock() {
        guard.iter().any(|a| a.id == app_id)
    } else {
        false
    }
}

pub fn toggle_favorite(app: &AppSummary) -> bool {
    if let Ok(mut guard) = get_favorites_mutex().lock() {
        if let Some(pos) = guard.iter().position(|a| a.id == app.id) {
            guard.remove(pos);
            save_favorites_list(&guard);
            false
        } else {
            guard.push(app.clone());
            save_favorites_list(&guard);
            true
        }
    } else {
        false
    }
}

pub fn get_favorites() -> Vec<AppSummary> {
    if let Ok(guard) = get_favorites_mutex().lock() {
        guard.clone()
    } else {
        Vec::new()
    }
}

// ============================================================================
// HISTORIA WYSZUKIWANIA (~/.config/lstore/search_history.json)
// ============================================================================
fn search_history_path() -> std::path::PathBuf {
    let mut path = glib::user_config_dir();
    path.push("lstore");
    let _ = std::fs::create_dir_all(&path);
    path.push("search_history.json");
    path
}

fn get_search_history_mutex() -> &'static Mutex<Vec<String>> {
    &SEARCH_HISTORY_CACHE
}

pub fn record_search_query(query: &str) {
    let q = query.trim();
    if q.len() < 2 {
        return;
    }
    if let Ok(mut guard) = get_search_history_mutex().lock() {
        guard.retain(|existing| existing.to_lowercase() != q.to_lowercase());
        guard.insert(0, q.to_string());
        if guard.len() > 10 {
            guard.truncate(10);
        }
        if let Ok(json) = serde_json::to_string_pretty(&*guard) {
            let _ = std::fs::write(search_history_path(), json);
        }
    }
}

pub fn get_search_history() -> Vec<String> {
    if let Ok(guard) = get_search_history_mutex().lock() {
        guard.clone()
    } else {
        Vec::new()
    }
}

pub fn clear_search_history() {
    if let Ok(mut guard) = get_search_history_mutex().lock() {
        guard.clear();
        let _ = std::fs::write(search_history_path(), "[]");
    }
}
