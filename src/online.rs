//! Dodatki z sieci: popularność z Flathuba, opinie ODRS i obrazki.
//! Bez sieci sklep działa dalej, po prostu bez nich.

use std::io::Read;
use std::path::PathBuf;
use std::sync::LazyLock;
use std::time::Duration;

static AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(12))
        .user_agent("LStore/3 (Linux)")
        .build()
});

const MAX_IMAGE_BYTES: u64 = 12 * 1024 * 1024;

pub fn cache_dir() -> PathBuf {
    let dir = gtk4::glib::user_cache_dir().join("lstore");
    let _ = std::fs::create_dir_all(dir.join("images"));
    dir
}

/// Identyfikatory od najpopularniejszych; z pamięci, gdy sieci brak.
pub fn popular() -> Vec<String> {
    let cache = cache_dir().join("popular.json");
    let fetched = AGENT
        .get("https://flathub.org/api/v2/collection/popular?page=1&per_page=250")
        .call()
        .ok()
        .and_then(|r| r.into_json::<serde_json::Value>().ok())
        .map(|v| popular_ids(&v))
        .filter(|ids| !ids.is_empty());
    if let Some(ids) = fetched {
        if let Ok(json) = serde_json::to_string(&ids) {
            let _ = std::fs::write(&cache, json);
        }
        return ids;
    }
    std::fs::read_to_string(&cache)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn popular_ids(v: &serde_json::Value) -> Vec<String> {
    v["hits"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|h| h["app_id"].as_str().map(str::to_string))
        .collect()
}

pub struct Review {
    pub author: String,
    pub stars: u8,
    pub title: String,
    pub text: String,
}

pub fn reviews(app_id: &str) -> Vec<Review> {
    let url = format!("https://odrs.gnome.org/1.0/reviews/api/app/{app_id}");
    let Some(v) = AGENT.get(&url).call().ok().and_then(|r| r.into_json::<serde_json::Value>().ok()) else {
        return Vec::new();
    };
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| {
            let text = r["description"].as_str()?.trim();
            (!text.is_empty()).then(|| Review {
                author: r["user_display"].as_str().unwrap_or("Anonim").to_string(),
                // ODRS liczy ocenę w skali 0–100.
                stars: ((r["rating"].as_u64().unwrap_or(0) + 10) / 20).min(5) as u8,
                title: r["summary"].as_str().unwrap_or_default().to_string(),
                text: text.to_string(),
            })
        })
        .take(6)
        .collect()
}

/// Plik obrazka w pamięci podręcznej, pobrany w razie potrzeby.
pub fn image(url: &str) -> Option<PathBuf> {
    let path = cache_dir().join("images").join(format!("{:016x}", fnv(url)));
    if path.is_file() {
        return Some(path);
    }
    let mut bytes = Vec::new();
    AGENT.get(url).call().ok()?.into_reader().take(MAX_IMAGE_BYTES).read_to_end(&mut bytes).ok()?;
    let part = path.with_extension(format!("part{}", std::process::id()));
    std::fs::write(&part, bytes).ok()?;
    std::fs::rename(&part, &path).ok()?;
    Some(path)
}

fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
}
