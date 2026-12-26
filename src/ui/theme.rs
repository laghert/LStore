//! Motyw „Liquid Glass” (ciemny i jasny) z akcentem użytkownika.
//!
//! Zgodny z zakazami `ARCHITECTURE.md`: bez przejść CSS dla geometrii/układu
//! (wyłącznie kolorowe przejścia do 150 ms) i bez `box-shadow` na kartach.

use gtk4::gdk;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Dark,
    Light,
}

const DEFAULT_ACCENT: &str = "#3584e4";

/// Odczytuje tryb jasny/ciemny z `LSTORE_THEME`, `config.toml` CrystalDE albo ustawień GTK.
pub fn preferred_mode() -> Mode {
    if let Ok(val) = std::env::var("LSTORE_THEME") {
        match val.trim().to_ascii_lowercase().as_str() {
            "light" | "jasny" => return Mode::Light,
            "dark" | "ciemny" => return Mode::Dark,
            _ => {}
        }
    }
    if let Some(cfg) = read_crystal_config() {
        for line in cfg.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("color_scheme") {
                if rest.contains("light") {
                    return Mode::Light;
                }
                if rest.contains("dark") {
                    return Mode::Dark;
                }
            }
            if let Some(rest) = trimmed.strip_prefix("gtk_theme") {
                let lower = rest.to_ascii_lowercase();
                if lower.contains("light") {
                    return Mode::Light;
                }
                if lower.contains("dark") {
                    return Mode::Dark;
                }
            }
        }
    }
    Mode::Dark
}

/// Odczytuje akcent użytkownika z `LSTORE_ACCENT` albo z `~/.config/crystalde/config.toml`.
pub fn user_accent() -> String {
    if let Ok(val) = std::env::var("LSTORE_ACCENT") {
        if let Some(hex) = sanitize_hex(&val) {
            return hex;
        }
    }
    if let Some(cfg) = read_crystal_config() {
        for line in cfg.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("accent") {
                if let Some((_, value)) = rest.split_once('=') {
                    let clean = value.trim().trim_matches('"').trim_matches('\'');
                    if let Some(hex) = sanitize_hex(clean) {
                        return hex;
                    }
                }
            }
        }
    }
    DEFAULT_ACCENT.to_string()
}

fn sanitize_hex(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(s.to_ascii_lowercase())
    } else {
        None
    }
}

fn read_crystal_config() -> Option<String> {
    let path = glib::user_config_dir().join("crystalde").join("config.toml");
    std::fs::read_to_string(path).ok()
}

fn hex_to_rgb(hex: &str) -> (u8, u8, u8) {
    let r = u8::from_str_radix(&hex[1..3], 16).unwrap_or(53);
    let g = u8::from_str_radix(&hex[3..5], 16).unwrap_or(132);
    let b = u8::from_str_radix(&hex[5..7], 16).unwrap_or(228);
    (r, g, b)
}

pub fn install(display: &gdk::Display, mode: Mode, accent: &str) {
    if let Some(settings) = gtk4::Settings::default() {
        #[allow(deprecated)] // bez libadwaity to jedyny przełącznik trybu motywu
        settings.set_gtk_application_prefer_dark_theme(mode == Mode::Dark);
    }
    calcite::style::install(display);
    let provider = gtk4::CssProvider::new();
    provider.load_from_string(&build_css(mode, accent));
    gtk4::style_context_add_provider_for_display(
        display,
        &provider,
        gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

pub fn build_css(mode: Mode, accent: &str) -> String {
    let accent = sanitize_hex(accent).unwrap_or_else(|| DEFAULT_ACCENT.to_string());
    let (ar, ag, ab) = hex_to_rgb(&accent);
    let accent_soft = format!("rgba({ar}, {ag}, {ab}, 0.18)");
    let accent_hover = format!("rgba({ar}, {ag}, {ab}, 0.88)");

    let (
        bg,
        fg,
        fg_secondary,
        fg_muted,
        glass,
        glass_subtle,
        glass_hover,
        border,
        border_strong,
        nav_active_bg,
        nav_active_fg,
        badge_bg,
        badge_fg,
        badge_active_bg,
        badge_active_fg,
        btn_bg,
        btn_fg,
        btn_hover,
        btn_disabled_fg,
        danger_bg,
        danger_fg,
        toast_bg,
        toast_fg,
        shot_bg,
        search_bg,
        trough_bg,
        source_flathub_fg,
        source_pacman_fg,
        source_aur_fg,
        source_system_fg,
        source_snap_fg,
        source_ubuntu_fg,
        ok_fg,
        warn_fg,
    ) = match mode {
        Mode::Dark => (
            "#101217",
            "#f2f3f7",
            "#c9ccd6",
            "#a9adba",
            "rgba(255, 255, 255, 0.06)",
            "rgba(255, 255, 255, 0.04)",
            "rgba(255, 255, 255, 0.10)",
            "rgba(255, 255, 255, 0.09)",
            "rgba(255, 255, 255, 0.16)",
            "#ffffff",
            "#0e1015",
            "rgba(255, 255, 255, 0.16)",
            "#ffffff",
            "#101217",
            "#ffffff",
            "rgba(255, 255, 255, 0.12)",
            "#ffffff",
            "rgba(255, 255, 255, 0.19)",
            "#828796",
            "rgba(255, 95, 87, 0.14)",
            "#ff8f8a",
            "#222631",
            "#f2f3f7",
            "rgba(255, 255, 255, 0.05)",
            "rgba(255, 255, 255, 0.06)",
            "rgba(255, 255, 255, 0.10)",
            "#8ec5ff",
            "#ffd180",
            "#9be2ff",
            "#9ff5be",
            "#d8ccff",
            "#ffb478",
            "#7ee2a8",
            "#ffd180",
        ),
        Mode::Light => (
            "#eef0f5",
            "#14171f",
            "#3c4252",
            "#5c6375",
            "rgba(255, 255, 255, 0.78)",
            "rgba(255, 255, 255, 0.56)",
            "rgba(255, 255, 255, 0.96)",
            "rgba(16, 18, 23, 0.10)",
            "rgba(16, 18, 23, 0.18)",
            "#14171f",
            "#ffffff",
            "rgba(16, 18, 23, 0.11)",
            "#14171f",
            "#ffffff",
            "#14171f",
            "rgba(16, 18, 23, 0.08)",
            "#14171f",
            "rgba(16, 18, 23, 0.14)",
            "#8d93a3",
            "rgba(217, 48, 37, 0.11)",
            "#b42318",
            "#1e222b",
            "#f5f7fb",
            "rgba(16, 18, 23, 0.06)",
            "rgba(255, 255, 255, 0.85)",
            "rgba(16, 18, 23, 0.10)",
            "#185abc",
            "#9a5800",
            "#006080",
            "#166534",
            "#5b21b6",
            "#9a3412",
            "#166534",
            "#9a5800",
        ),
    };

    format!(
        r#"
window.lstore {{
  background: {bg};
  color: {fg};
}}

/* Globalny, widoczny fokus klawiatury */
button:focus-visible,
entry:focus-visible,
searchentry:focus-visible,
gridview.apps > child:focus-visible,
linkbutton:focus-visible {{
  outline: 2px solid {accent};
  outline-offset: 2px;
}}

/* Pasek boczny */
.sidebar-shell {{
  padding: 12px 0 12px 12px;
}}

.sidebar {{
  background: {glass};
  border: 1px solid {border};
  border-radius: 26px;
  padding: 16px 12px;
}}

.window-row {{
  min-height: 26px;
  padding: 0 2px;
}}

.brand-name {{
  font-size: 18px;
  font-weight: 800;
  letter-spacing: -0.02em;
  color: {fg};
  padding: 0 6px;
}}

entry.store-search,
.store-search {{
  min-height: 44px;
  border-radius: 999px;
  background: {search_bg};
  border: 1px solid {border};
  padding: 0 14px;
  color: {fg};
  font-size: 14px;
  transition: background-color 120ms ease-out, border-color 120ms ease-out;
}}

.store-search:focus-within {{
  background: {accent_soft};
  border-color: {accent};
}}

.shortcut-hint {{
  font-size: 12px;
  font-weight: 600;
  color: {fg_muted};
  padding: 0 2px;
}}

button.nav {{
  background: transparent;
  border: none;
  box-shadow: none;
  min-height: 44px;
  padding: 0 16px;
  margin: 1px 0;
  border-radius: 999px;
  font-size: 15px;
  font-weight: 500;
  color: {fg_secondary};
  transition: background-color 120ms ease-out, color 120ms ease-out;
}}

button.nav:hover {{
  background: {glass_hover};
  color: {fg};
}}

button.nav.current {{
  background: {nav_active_bg};
  color: {nav_active_fg};
  font-weight: 700;
}}

.badge {{
  background: {badge_bg};
  color: {badge_fg};
  border-radius: 999px;
  padding: 1px 8px;
  font-size: 12px;
  font-weight: 700;
  min-height: 18px;
}}

button.nav.current .badge {{
  background: {badge_active_bg};
  color: {badge_active_fg};
}}

.sidebar-sep {{
  margin-top: 14px;
}}

.queue-card {{
  background: {glass_subtle};
  border: 1px solid {border};
  border-radius: 18px;
  padding: 12px 14px;
  font-size: 13px;
  font-weight: 600;
  color: {fg};
}}

progressbar > trough {{
  min-height: 6px;
  border-radius: 999px;
  background: {trough_bg};
  border: none;
}}

progressbar > trough > progress {{
  min-height: 6px;
  border-radius: 999px;
  background: {accent};
  border: none;
}}

/* Strony i typografia */
.page {{
  padding: 20px 28px 28px 28px;
}}

.grid-header {{
  padding: 20px 28px 10px 28px;
}}

.page-title {{
  font-size: 34px;
  font-weight: 800;
  letter-spacing: -0.02em;
  color: {fg};
}}

.app-title {{
  font-size: 36px;
  font-weight: 800;
  letter-spacing: -0.02em;
  color: {fg};
}}

.heading {{
  font-size: 21px;
  font-weight: 700;
  color: {fg};
}}

.section-title {{
  font-size: 18px;
  font-weight: 700;
  color: {fg};
}}

.title {{
  font-size: 20px;
  font-weight: 700;
  color: {fg};
}}

.name {{
  font-size: 15px;
  font-weight: 700;
  color: {fg};
}}

.dim {{
  color: {fg_muted};
  font-size: 13px;
}}

.body {{
  color: {fg_secondary};
  font-size: 15px;
}}

.rank-num {{
  font-size: 16px;
  font-weight: 700;
  color: {fg_muted};
  min-width: 20px;
}}

.ok-text {{
  color: {ok_fg};
  font-size: 13px;
  font-weight: 700;
}}

.warning {{
  color: {warn_fg};
  font-size: 13px;
  font-weight: 600;
}}

/* Przyciski */
button.pill {{
  border-radius: 999px;
  min-height: 40px;
  min-width: 96px;
  padding: 0 22px;
  font-size: 14px;
  font-weight: 700;
  border: none;
  box-shadow: none;
  background: {btn_bg};
  color: {btn_fg};
  transition: background-color 120ms ease-out, color 120ms ease-out;
}}

button.pill:hover {{
  background: {btn_hover};
}}

button.pill:disabled {{
  color: {btn_disabled_fg};
}}

button.pill.primary {{
  background: {accent};
  color: #ffffff;
}}

button.pill.primary:hover {{
  background: {accent_hover};
}}

button.pill.primary:disabled {{
  background: {accent_soft};
  color: {fg_secondary};
}}

button.pill.big {{
  min-height: 44px;
  padding: 0 24px;
  font-size: 15px;
}}

button.pill.danger {{
  background: {danger_bg};
  color: {danger_fg};
}}

button.pill.danger:hover {{
  background: rgba(255, 95, 87, 0.24);
}}

button.pill.ghost {{
  background: {glass};
  border: 1px solid {border_strong};
  color: {fg};
}}

button.pill.ghost:hover {{
  background: {glass_hover};
}}

button.pill.on-hero {{
  background: #ffffff;
  color: #16181f;
  min-width: 82px;
  min-height: 40px;
  padding: 0 18px;
  font-size: 14px;
}}

button.pill.on-hero:hover {{
  background: #e9ecf2;
}}

button.icon-button {{
  border-radius: 999px;
  min-width: 40px;
  min-height: 40px;
  padding: 0;
  background: {btn_bg};
  border: none;
  box-shadow: none;
  color: {fg};
  transition: background-color 120ms ease-out;
}}

button.icon-button:hover {{
  background: {btn_hover};
}}

button.link {{
  background: transparent;
  border: none;
  box-shadow: none;
  color: {fg_secondary};
  padding: 4px 2px;
  font-size: 14px;
  font-weight: 600;
  transition: color 120ms ease-out;
}}

button.link:hover {{
  color: {fg};
}}

button.chip {{
  min-height: 36px;
  padding: 0 16px;
  border-radius: 999px;
  background: {glass};
  border: 1px solid {border};
  box-shadow: none;
  font-size: 13px;
  font-weight: 600;
  color: {fg_secondary};
  transition: background-color 120ms ease-out, color 120ms ease-out, border-color 120ms ease-out;
}}

button.chip:hover {{
  background: {glass_hover};
  color: {fg};
}}

button.chip.active,
button.chip:checked {{
  background: {nav_active_bg};
  color: {nav_active_fg};
  border-color: transparent;
  font-weight: 700;
}}

/* Karty, wiersze i panele szklane */
.glass-panel {{
  background: {glass};
  border: 1px solid {border};
  border-radius: 26px;
  padding: 6px 20px;
}}

.glass-panel-subtle {{
  background: {glass_subtle};
  border: 1px solid {border};
  border-radius: 26px;
  padding: 6px 20px;
}}

.side-panel {{
  background: {glass};
  border: 1px solid {border};
  border-radius: 26px;
  padding: 20px;
}}

.panel-row {{
  padding: 12px 0;
  border-top: 1px solid {border};
}}

.list-item {{
  padding: 12px 0;
  border-bottom: 1px solid {border};
}}

.list-item-last {{
  padding: 12px 0;
}}

.ranked-row {{
  min-height: 74px;
  border-bottom: 1px solid {border};
  padding: 4px 0;
}}

button.row-open {{
  background: transparent;
  border: none;
  box-shadow: none;
  padding: 6px 8px;
  border-radius: 14px;
  font-weight: normal;
  transition: background-color 120ms ease-out;
}}

button.row-open:hover {{
  background: {glass_hover};
}}

/* Karty polecane (Odkrywaj i Kategorie) */
.hero-card {{
  border-radius: 26px;
  border: 1px solid rgba(255, 255, 255, 0.12);
  padding: 24px;
  min-height: 276px;
  color: #ffffff;
}}

.hero-cat-0 {{ background: #1f3a5f; }}
.hero-cat-1 {{ background: #5a2a3c; }}
.hero-cat-2 {{ background: #3a244d; }}
.hero-cat-3 {{ background: #1f4d43; }}
.hero-cat-4 {{ background: #4a3520; }}

.hero-kicker {{
  font-size: 13px;
  font-weight: 600;
  color: rgba(255, 255, 255, 0.88);
}}

.hero-title {{
  font-size: 28px;
  font-weight: 800;
  letter-spacing: -0.01em;
  color: #ffffff;
}}

.hero-app-name {{
  font-size: 15px;
  font-weight: 700;
  color: #ffffff;
}}

.cat-featured {{
  border-radius: 26px;
  border: 1px solid rgba(255, 255, 255, 0.12);
  background: #3a244d;
  padding: 22px 24px;
  color: #ffffff;
}}

button.shortcut-chip {{
  min-height: 44px;
  padding: 0 18px;
  border-radius: 14px;
  background: {glass};
  border: 1px solid {border};
  box-shadow: none;
  font-size: 14px;
  font-weight: 600;
  color: {fg};
  transition: background-color 120ms ease-out;
}}

button.shortcut-chip:hover {{
  background: {glass_hover};
}}

/* Zrzuty ekranu */
.shot {{
  border-radius: 18px;
  background: {shot_bg};
  border: 1px solid {border};
}}

button.shot-thumb {{
  padding: 0;
  background: transparent;
  border: 2px solid transparent;
  border-radius: 18px;
  box-shadow: none;
  transition: border-color 120ms ease-out;
}}

button.shot-thumb:hover {{
  border-color: {border_strong};
}}

button.shot-thumb.active {{
  border-color: {accent};
}}

/* Etykiety źródeł */
.source {{
  border-radius: 999px;
  padding: 2px 8px;
  font-size: 11px;
  font-weight: 700;
  background: {glass_hover};
  color: {fg_secondary};
}}

.source-flathub {{
  background: {accent_soft};
  color: {source_flathub_fg};
}}

.source-pacman,
.source-arch {{
  background: rgba(245, 166, 35, 0.18);
  color: {source_pacman_fg};
}}

.source-aur {{
  background: rgba(56, 189, 248, 0.18);
  color: {source_aur_fg};
}}

.source-system {{
  background: rgba(74, 222, 128, 0.18);
  color: {source_system_fg};
}}

.source-snap {{
  background: rgba(167, 139, 250, 0.18);
  color: {source_snap_fg};
}}

.source-ubuntu {{
  background: rgba(240, 150, 60, 0.18);
  color: {source_ubuntu_fg};
}}

/* Siatka aplikacji */
gridview.apps {{
  background: transparent;
  padding: 0 20px 24px 20px;
}}

gridview.apps > child {{
  border-radius: 16px;
  padding: 2px;
  margin: 2px 6px;
  transition: background-color 120ms ease-out;
}}

gridview.apps > child:hover {{
  background: {glass};
}}

.grid-row {{
  padding: 10px 12px;
}}

/* Karta stopki Dynamic Island / offline */
.footer-bar {{
  border-radius: 18px;
  background: {glass_subtle};
  border: 1px solid {border};
  padding: 12px 18px;
}}

.offline-banner {{
  border-radius: 18px;
  background: rgba(245, 166, 35, 0.14);
  border: 1px solid rgba(245, 166, 35, 0.30);
  padding: 12px 18px;
}}

.info-card {{
  background: {glass};
  border: 1px solid {border};
  border-radius: 18px;
  padding: 14px 16px;
}}

/* Powiadomienie na dole okna */
.toast-wrap {{
  padding: 18px;
}}

.toast {{
  background: {toast_bg};
  color: {toast_fg};
  border: 1px solid {border_strong};
  border-radius: 14px;
  padding: 12px 18px;
}}

/* Monogram dla pakietów bez ikony */
.monogram {{
  border-radius: 12px;
  font-weight: 800;
  color: #ffffff;
}}

.monogram.small {{
  min-width: 44px;
  min-height: 44px;
  font-size: 18px;
}}

.monogram.large {{
  min-width: 96px;
  min-height: 96px;
  border-radius: 25px;
  font-size: 40px;
}}

.tint-0 {{ background: #8e3f9e; }}
.tint-1 {{ background: #b85a12; }}
.tint-2 {{ background: #2b6cb0; }}
.tint-3 {{ background: #2f6b4f; }}
.tint-4 {{ background: #3f4553; }}
.tint-5 {{ background: #3a46a8; }}

.command,
.log {{
  font-family: monospace;
  font-size: 12px;
  color: {fg_secondary};
}}

.waiting {{
  padding: 12px 4px;
}}

.drop-zone {{
  border: 2px dashed {border_strong};
  border-radius: 26px;
  padding: 32px 24px;
  background: {glass};
}}

.banner-title {{
  font-size: 26px;
  font-weight: 800;
  letter-spacing: -0.02em;
  color: {fg};
}}

.banner-text {{
  font-size: 14px;
  color: {fg_secondary};
}}
"#
    )
}
