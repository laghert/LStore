//! Katalog aplikacji czytany z lokalnych plików AppStream, które utrzymuje flatpak.
//! Dzięki temu przeglądanie i szukanie działa od razu, także bez sieci.

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};

use roxmltree::Node;

#[derive(Debug, Clone, Default)]
pub struct App {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub developer: String,
    pub description: String,
    pub license: String,
    pub homepage: String,
    pub categories: Vec<String>,
    pub keywords: Vec<String>,
    pub icon: Option<PathBuf>,
    pub screenshots: Vec<String>,
    pub release_version: String,
    pub release_notes: String,
    /// Kiedy wyszło ostatnie wydanie (czas uniksowy, 0 = nie wiadomo).
    pub updated: i64,
    pub verified: bool,
    /// Pełny ref, np. `app/org.gimp.GIMP/x86_64/stable`.
    pub flatpak_ref: String,
    pub remote: String,
    /// Źródło z instalacji systemowej (inaczej z instalacji użytkownika).
    pub system: bool,
}

/// Jedno źródło: katalog z `appstream.xml.gz` i ikonami.
pub struct Source {
    pub dir: PathBuf,
    pub remote: String,
    pub system: bool,
}

#[derive(Default)]
pub struct Catalog {
    pub apps: Vec<App>,
    by_id: HashMap<String, usize>,
}

/// Język opisów: z `LANG`, np. `pl_PL.UTF-8` → `pl`.
pub fn language() -> String {
    let lang = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()))
        .unwrap_or_default();
    lang.split(['_', '.', '@']).next().unwrap_or("en").to_string()
}

impl Catalog {
    /// Wcześniejsze źródło wygrywa, gdy kilka ma tę samą aplikację.
    pub fn load(sources: &[Source]) -> Catalog {
        let lang = language();
        let mut catalog = Catalog::default();
        for source in sources {
            let Some(xml) = read_xml(&source.dir) else { continue };
            for app in parse(&xml, &lang, &source.dir) {
                catalog.add(App {
                    remote: source.remote.clone(),
                    system: source.system,
                    ..app
                });
            }
        }
        catalog
    }

    fn add(&mut self, app: App) {
        if !self.by_id.contains_key(&app.id) {
            self.by_id.insert(app.id.clone(), self.apps.len());
            self.apps.push(app);
        }
    }

    pub fn index_of(&self, id: &str) -> Option<usize> {
        self.by_id.get(id).copied()
    }

    pub fn get(&self, id: &str) -> Option<&App> {
        self.index_of(id).map(|i| &self.apps[i])
    }

    /// Wyniki od najtrafniejszych; `rank` rozstrzyga remisy (mniejszy = popularniejsza).
    pub fn search(&self, query: &str, rank: &dyn Fn(&str) -> usize) -> Vec<usize> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        let mut hits: Vec<(u8, usize, String, usize)> = self
            .apps
            .iter()
            .enumerate()
            .filter_map(|(i, a)| {
                let name = a.name.to_lowercase();
                let score = if name == q {
                    0
                } else if name.starts_with(&q) {
                    1
                } else if name.contains(&q) {
                    2
                } else if a.keywords.iter().any(|k| k.starts_with(&q)) || a.id.to_lowercase().contains(&q) {
                    3
                } else if a.summary.to_lowercase().contains(&q) || a.developer.to_lowercase().contains(&q) {
                    4
                } else {
                    return None;
                };
                Some((score, rank(&a.id), name, i))
            })
            .collect();
        hits.sort();
        hits.into_iter().map(|h| h.3).collect()
    }

    pub fn in_category(&self, category: &str, rank: &dyn Fn(&str) -> usize) -> Vec<usize> {
        let mut out: Vec<usize> = (0..self.apps.len())
            .filter(|&i| self.apps[i].categories.iter().any(|c| c == category))
            .collect();
        out.sort_by_cached_key(|&i| (rank(&self.apps[i].id), self.apps[i].name.to_lowercase()));
        out
    }

    /// Aplikacje dzielące najwięcej kategorii z podaną.
    pub fn similar(&self, id: &str, rank: &dyn Fn(&str) -> usize, limit: usize) -> Vec<usize> {
        let Some(app) = self.get(id) else { return Vec::new() };
        let wanted: HashSet<&str> = app.categories.iter().map(String::as_str).collect();
        let mut scored: Vec<(usize, usize, usize)> = self
            .apps
            .iter()
            .enumerate()
            .filter(|(_, a)| a.id != id)
            .filter_map(|(i, a)| {
                let shared = a.categories.iter().filter(|c| wanted.contains(c.as_str())).count();
                (shared > 0).then(|| (usize::MAX - shared, rank(&a.id), i))
            })
            .collect();
        scored.sort();
        scored.into_iter().take(limit).map(|s| s.2).collect()
    }
}

fn read_xml(dir: &Path) -> Option<String> {
    let file = std::fs::File::open(dir.join("appstream.xml.gz")).ok()?;
    let mut xml = String::new();
    flate2::read::GzDecoder::new(file).read_to_string(&mut xml).ok()?;
    Some(xml)
}

const XML_NS: &str = "http://www.w3.org/XML/1998/namespace";

fn lang_of<'a>(node: Node<'a, '_>) -> Option<&'a str> {
    node.attribute((XML_NS, "lang"))
}

fn children<'a, 'i>(node: Node<'a, 'i>, tag: &'static str) -> impl Iterator<Item = Node<'a, 'i>> {
    node.children().filter(move |c| c.has_tag_name(tag))
}

fn child<'a, 'i>(node: Node<'a, 'i>, tag: &'static str) -> Option<Node<'a, 'i>> {
    children(node, tag).next()
}

/// Cały tekst elementu ze scalonymi odstępami.
fn text(node: Node) -> String {
    let raw: String = node.descendants().filter(|n| n.is_text()).filter_map(|n| n.text()).collect();
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Tekst w języku użytkownika, a gdy go brak, domyślny (angielski).
fn localized(node: Node, tag: &'static str, lang: &str) -> String {
    children(node, tag)
        .find(|c| lang_of(*c) == Some(lang))
        .or_else(|| children(node, tag).find(|c| lang_of(*c).is_none()))
        .map(text)
        .unwrap_or_default()
}

/// Akapity i punkty list z `<description>`.
fn description(node: Node, lang: &str) -> String {
    let wanted = |want: Option<&str>| {
        let mut out = Vec::new();
        for desc in children(node, "description") {
            for block in desc.descendants().filter(|n| n.has_tag_name("p") || n.has_tag_name("li")) {
                if lang_of(block).or_else(|| lang_of(desc)) == want {
                    let line = text(block);
                    out.push(if block.has_tag_name("li") { format!("•  {line}") } else { line });
                }
            }
        }
        out.join("\n\n")
    };
    let local = wanted(Some(lang));
    if local.is_empty() { wanted(None) } else { local }
}

fn parse(xml: &str, lang: &str, dir: &Path) -> Vec<App> {
    let Ok(doc) = roxmltree::Document::parse(xml) else {
        return Vec::new();
    };
    children(doc.root_element(), "component")
        .filter(|c| matches!(c.attribute("type"), Some("desktop-application" | "desktop")))
        .filter_map(|c| parse_app(c, lang, dir))
        .collect()
}

fn parse_app(c: Node, lang: &str, dir: &Path) -> Option<App> {
    let bundle = children(c, "bundle").find(|b| b.attribute("type") == Some("flatpak"))?;
    let flatpak_ref = text(bundle);
    // Identyfikator z refa: w <id> bywa jeszcze przyrostek `.desktop`.
    let id = flatpak_ref.split('/').nth(1)?.to_string();
    let name = localized(c, "name", lang);
    if name.is_empty() {
        return None;
    }
    let developer = child(c, "developer")
        .map(|d| localized(d, "name", lang))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| localized(c, "developer_name", lang));
    let icon = ["128", "64"].iter().find_map(|size| {
        let file = children(c, "icon")
            .find(|i| i.attribute("type") == Some("cached") && i.attribute("width") == Some(size) && i.attribute("scale").is_none())?;
        let path = dir.join("icons").join(format!("{size}x{size}")).join(text(file));
        path.is_file().then_some(path)
    });
    let screenshots = child(c, "screenshots")
        .map(|s| {
            children(s, "screenshot")
                .filter_map(|shot| {
                    // Miniatura o szerokości najbliższej 752 px: ostra, a nie waży megabajtów.
                    children(shot, "image")
                        .min_by_key(|i| {
                            let w: i64 = i.attribute("width").and_then(|w| w.parse().ok()).unwrap_or(4000);
                            (w - 752).abs()
                        })
                        .map(text)
                        .filter(|u| u.starts_with("https://"))
                })
                .take(6)
                .collect()
        })
        .unwrap_or_default();
    let release = child(c, "releases").and_then(|r| child(r, "release"));
    Some(App {
        id,
        name,
        summary: localized(c, "summary", lang),
        developer,
        description: description(c, lang),
        license: child(c, "project_license").map(text).unwrap_or_default(),
        homepage: children(c, "url")
            .find(|u| u.attribute("type") == Some("homepage"))
            .map(text)
            .unwrap_or_default(),
        categories: child(c, "categories")
            .map(|n| children(n, "category").map(text).collect())
            .unwrap_or_default(),
        keywords: child(c, "keywords")
            .map(|n| children(n, "keyword").map(|k| text(k).to_lowercase()).collect())
            .unwrap_or_default(),
        icon,
        screenshots,
        release_version: release.and_then(|r| r.attribute("version")).unwrap_or_default().to_string(),
        updated: release.and_then(|r| r.attribute("timestamp")).and_then(|t| t.parse().ok()).unwrap_or(0),
        release_notes: release.map(|r| description(r, lang)).unwrap_or_default(),
        verified: child(c, "custom").is_some_and(|n| {
            children(n, "value").any(|v| v.attribute("key") == Some("flathub::verification::verified") && text(v) == "true")
        }),
        flatpak_ref,
        remote: String::new(),
        system: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<components>
      <component type="desktop-application">
        <id>org.example.Paint.desktop</id>
        <name>Paint &amp; Draw</name><name xml:lang="pl">Malarz</name>
        <summary>Draw things</summary>
        <description><p>Hello <em>world</em></p><ul><li>One</li></ul><p xml:lang="pl">Cześć</p></description>
        <categories><category>Graphics</category></categories>
        <bundle type="flatpak">app/org.example.Paint/x86_64/stable</bundle>
      </component>
      <component type="runtime"><id>org.example.Platform</id><name>Runtime</name></component>
    </components>"#;

    fn catalog(lang: &str) -> Catalog {
        let mut c = Catalog::default();
        for app in parse(XML, lang, Path::new("/nowhere")) {
            c.add(app);
        }
        c
    }

    #[test]
    fn reads_only_apps_in_the_user_language() {
        let en = catalog("de");
        assert_eq!(en.apps.len(), 1);
        assert_eq!(en.apps[0].id, "org.example.Paint");
        assert_eq!(en.apps[0].name, "Paint & Draw");
        assert_eq!(en.apps[0].description, "Hello world\n\n•  One");
        let pl = catalog("pl");
        assert_eq!(pl.apps[0].name, "Malarz");
        assert_eq!(pl.apps[0].description, "Cześć");
    }

    #[test]
    fn search_matches_name_and_summary() {
        let c = catalog("en");
        let rank = |_: &str| 0;
        assert_eq!(c.search("pai", &rank), [0]);
        assert_eq!(c.search("things", &rank), [0]);
        assert!(c.search("zzz", &rank).is_empty());
        assert!(c.search("  ", &rank).is_empty());
    }
}
