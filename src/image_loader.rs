use gdk4::Texture;
use glib::Bytes;
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};

/// Maksymalna liczba tekstur trzymanych w RAM (ikony + zrzuty Flathub); tekstury
/// w GTK są GPU-resident i kosztują VRAM, więc cache musi być ograniczony.
const MEM_MAX_ENTRIES: usize = 160;

pub struct ImageCache {
    cache_dir: PathBuf,
    memory_cache: Mutex<ImageMem>,
    app_icon_urls: Mutex<HashMap<String, String>>,
}

struct ImageMem {
    map: HashMap<String, Texture>,
    order: VecDeque<String>,
}

impl ImageMem {
    fn insert(&mut self, url: String, tex: Texture) {
        if self.map.insert(url.clone(), tex).is_none() {
            self.order.push_back(url);
        }
        while self.order.len() > MEM_MAX_ENTRIES {
            let Some(old) = self.order.pop_front() else { break };
            self.map.remove(&old);
        }
    }
}

impl ImageCache {
    pub fn new() -> Self {
        let mut cache_dir = dirs_cache_dir().unwrap_or_else(|| PathBuf::from("/tmp"));
        cache_dir.push("lstore");
        cache_dir.push("images");
        let _ = fs::create_dir_all(&cache_dir);

        Self {
            cache_dir,
            memory_cache: Mutex::new(ImageMem {
                map: HashMap::new(),
                order: VecDeque::new(),
            }),
            app_icon_urls: Mutex::new(HashMap::new()),
        }
    }

    pub fn register_app_icon(&self, app_id: &str, icon_url: &str) {
        if !app_id.trim().is_empty() && !icon_url.trim().is_empty() {
            if let Ok(mut guard) = self.app_icon_urls.lock() {
                guard.insert(app_id.to_string(), icon_url.to_string());
            }
        }
    }

    pub fn get_app_icon_url(&self, app_id: &str) -> Option<String> {
        self.app_icon_urls
            .lock()
            .ok()
            .and_then(|g| g.get(app_id).cloned())
    }

    pub fn load_async<F>(&'static self, url: String, callback: F)
    where
        F: FnOnce(Option<Texture>) + 'static,
    {
        if url.trim().is_empty() {
            callback(None);
            return;
        }

        // Sprawdź pamięć podręczną RAM (zwolnij blokadę przed wywołaniem callbacku)
        let cached_tex = self
            .memory_cache
            .lock()
            .ok()
            .and_then(|guard| guard.map.get(&url).cloned());
        if let Some(tex) = cached_tex {
            callback(Some(tex));
            return;
        }

        let cache_file = self.url_to_filename(&url);
        let url_for_thread = url.clone();
        let url_for_cache = url;

        let (sender, receiver) = async_channel::bounded::<Option<Vec<u8>>>(1);

        glib::spawn_future_local(async move {
            if let Ok(bytes_opt) = receiver.recv().await {
                let texture = if let Some(bytes) = bytes_opt {
                    let glib_bytes = Bytes::from(&bytes);
                    Texture::from_bytes(&glib_bytes).ok()
                } else {
                    None
                };
                if let Some(tex) = texture.as_ref() {
                    if let Ok(mut guard) = self.memory_cache.lock() {
                        guard.insert(url_for_cache, tex.clone());
                    }
                }

                callback(texture);
            }
        });

        std::thread::spawn(move || {
            let bytes_opt = if cache_file.exists() {
                fs::read(&cache_file).ok()
            } else {
                let resp = ureq::get(&url_for_thread)
                    .set("User-Agent", "LStore/1.2 (Linux; Wayland)")
                    .call();

                if let Ok(response) = resp {
                    let mut reader = response.into_reader();
                    let mut buffer = Vec::new();
                    use std::io::Read;
                    if reader.read_to_end(&mut buffer).is_ok() && !buffer.is_empty() {
                        let _ = fs::write(&cache_file, &buffer);
                        Some(buffer)
                    } else {
                        None
                    }
                } else {
                    None
                }
            };

            let _ = sender.send_blocking(bytes_opt);
        });
    }

    pub fn cache_size_display(&self) -> String {
        let mut total_bytes: u64 = 0;
        let mut file_count: usize = 0;
        if let Ok(entries) = fs::read_dir(&self.cache_dir) {
            for entry in entries.flatten() {
                if let Ok(meta) = entry.metadata() {
                    if meta.is_file() {
                        total_bytes += meta.len();
                        file_count += 1;
                    }
                }
            }
        }
        let mb = total_bytes as f64 / (1024.0 * 1024.0);
        format!("{:.1} MB ({} plików)", mb, file_count)
    }

    pub fn clear_cache(&self) {
        if let Ok(mut guard) = self.memory_cache.lock() {
            guard.map.clear();
            guard.order.clear();
        }
        if let Ok(entries) = fs::read_dir(&self.cache_dir) {
            for entry in entries.flatten() {
                let _ = fs::remove_file(entry.path());
            }
        }
    }

    fn url_to_filename(&self, url: &str) -> PathBuf {
        let hash = simple_hash(url);
        let ext = if url.ends_with(".png") {
            "png"
        } else if url.ends_with(".jpg") || url.ends_with(".jpeg") {
            "jpg"
        } else if url.ends_with(".webp") {
            "webp"
        } else {
            "img"
        };
        self.cache_dir.join(format!("{}.{}", hash, ext))
    }
}

fn simple_hash(s: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h = (h ^ (b as u64)).wrapping_mul(0x100000001b3);
    }
    format!("{:016x}", h)
}

fn dirs_cache_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache"))
        })
}

// Globalny menedżer cache z LazyLock (Rust 2024 idiomatic)
static CACHE: LazyLock<ImageCache> = LazyLock::new(ImageCache::new);

pub fn get_global_image_cache() -> &'static ImageCache {
    &CACHE
}
