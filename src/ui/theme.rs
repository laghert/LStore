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
            "#14151a",
            "#f5f5f8",
            "#c9ccd6",
            "#a0a4b4",
            "rgba(255, 255, 255, 0.055)",
            "rgba(255, 255, 255, 0.035)",
            "rgba(255, 255, 255, 0.095)",
            "rgba(255, 255, 255, 0.085)",
            "rgba(255, 255, 255, 0.15)",
            "rgba(255, 255, 255, 0.12)",
            "#f5f5f8",
            "rgba(255, 255, 255, 0.16)",
            "#ffffff",
            "#ef4444",
            "#ffffff",
            "rgba(255, 255, 255, 0.10)",
            "#f5f5f8",
            "rgba(255, 255, 255, 0.16)",
            "#7a7f90",
            "rgba(255, 95, 87, 0.14)",
            "#ff8f8a",
            "#1f222c",
            "#f5f5f8",
            "rgba(255, 255, 255, 0.045)",
            "rgba(255, 255, 255, 0.075)",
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
            "#f4f5f8",
            "#12141a",
            "#3c4252",
            "#575d6d",
            "rgba(255, 255, 255, 0.86)",
            "rgba(255, 255, 255, 0.62)",
            "rgba(255, 255, 255, 0.98)",
            "rgba(18, 20, 26, 0.08)",
            "rgba(18, 20, 26, 0.15)",
            "rgba(18, 20, 26, 0.08)",
            "#12141a",
            "rgba(18, 20, 26, 0.10)",
            "#12141a",
            "#ef4444",
            "#ffffff",
            "rgba(18, 20, 26, 0.07)",
            "#12141a",
            "rgba(18, 20, 26, 0.12)",
            "#83899a",
            "rgba(217, 48, 37, 0.10)",
            "#b42318",
            "#1e222b",
            "#f5f7fb",
            "rgba(18, 20, 26, 0.05)",
            "rgba(255, 255, 255, 0.90)",
            "rgba(18, 20, 26, 0.10)",
            "#1d4ed8",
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

/* Karty polecane (Apple App Store editorial hero) */
.hero-card {{
  border-radius: 20px;
  border: 1px solid rgba(255, 255, 255, 0.15);
  padding: 0;
  min-height: 296px;
  color: #ffffff;
  overflow: hidden;
}}

.hero-top {{
  padding: 24px 26px 18px 26px;
}}

.hero-frosted {{
  background: rgba(14, 16, 22, 0.56);
  border-top: 1px solid rgba(255, 255, 255, 0.16);
  padding: 14px 22px;
}}

.hero-cat-0 {{
  background-image:
    radial-gradient(ellipse 80% 85% at 85% 25%, rgba(255, 138, 44, 0.72), transparent 62%),
    radial-gradient(ellipse 70% 85% at 82% 85%, rgba(56, 189, 248, 0.52), transparent 62%),
    linear-gradient(135deg, #0b1020 0%, #141a33 52%, #1d152a 100%);
}}
.hero-cat-1 {{
  background-image:
    radial-gradient(ellipse 85% 85% at 85% 20%, rgba(244, 114, 182, 0.72), transparent 62%),
    radial-gradient(ellipse 65% 80% at 65% 90%, rgba(139, 92, 246, 0.65), transparent 60%),
    linear-gradient(135deg, #1a0e26 0%, #2a1438 55%, #16182c 100%);
}}
.hero-cat-2 {{
  background-image:
    radial-gradient(ellipse 80% 85% at 80% 28%, rgba(45, 212, 191, 0.65), transparent 62%),
    radial-gradient(ellipse 60% 70% at 60% 90%, rgba(59, 130, 246, 0.55), transparent 60%),
    linear-gradient(135deg, #071b24 0%, #0d2b36 55%, #0f172a 100%);
}}
.hero-cat-3 {{
  background-image:
    radial-gradient(ellipse 80% 85% at 80% 25%, rgba(96, 165, 250, 0.65), transparent 62%),
    linear-gradient(135deg, #0e172a 0%, #1e293b 55%, #172554 100%);
}}
.hero-cat-4 {{
  background-image:
    radial-gradient(ellipse 80% 85% at 80% 25%, rgba(251, 191, 36, 0.55), transparent 62%),
    linear-gradient(135deg, #1c1917 0%, #292524 55%, #3f2817 100%);
}}

.eyebrow {{
  font-size: 11px;
  font-weight: 700;
  letter-spacing: 0.08em;
  color: {fg_muted};
}}

.hero-kicker {{
  font-size: 12px;
  font-weight: 700;
  letter-spacing: 0.06em;
  color: rgba(255, 255, 255, 0.86);
}}

.hero-title {{
  font-size: 27px;
  font-weight: 800;
  letter-spacing: -0.025em;
  color: #ffffff;
}}

.hero-app-name {{
  font-size: 15px;
  font-weight: 700;
  color: #ffffff;
}}

.hero-app-sub {{
  font-size: 12px;
  color: rgba(255, 255, 255, 0.78);
}}

.collection-banner {{
  border-radius: 20px;
  border: 1px solid rgba(255, 255, 255, 0.16);
  padding: 24px 26px;
  color: #ffffff;
  background-image:
    radial-gradient(ellipse 75% 90% at 85% 30%, rgba(45, 212, 191, 0.60), transparent 60%),
    radial-gradient(ellipse 60% 80% at 62% 90%, rgba(59, 130, 246, 0.52), transparent 60%),
    linear-gradient(135deg, #071b24 0%, #0d2b36 55%, #0f172a 100%);
}}

.shelf-card {{
  background: {glass};
  border: 1px solid {border};
  border-radius: 18px;
  padding: 16px;
  transition: background-color 120ms ease-out, border-color 120ms ease-out;
}}

.shelf-card:hover {{
  background: {glass_hover};
  border-color: {border_strong};
}}

/* Strona aplikacji — ambient header + metadata strip */
.detail-hero {{
  background-image:
    radial-gradient(ellipse 65% 110% at 12% 0%, rgba(168, 85, 247, 0.24), transparent 66%),
    radial-gradient(ellipse 55% 90% at 86% 10%, rgba(59, 130, 246, 0.20), transparent 65%);
  border-radius: 22px;
  border: 1px solid {border};
  padding: 22px 24px;
}}

.verified-pill {{
  background: rgba(34, 197, 94, 0.15);
  color: {ok_fg};
  border-radius: 999px;
  padding: 2px 10px;
  font-size: 11px;
  font-weight: 700;
}}

.meta-strip {{
  border-top: 1px solid {border};
  border-bottom: 1px solid {border};
  padding: 14px 4px;
}}

.meta-cell {{
  padding: 2px 12px;
  border-right: 1px solid {border};
}}

.meta-cell-last {{
  padding: 2px 12px;
}}

.meta-label {{
  font-size: 11px;
  font-weight: 700;
  letter-spacing: 0.06em;
  color: {fg_muted};
}}

.meta-value {{
  font-size: 18px;
  font-weight: 800;
  color: {fg};
}}

.meta-value-ok {{
  font-size: 16px;
  font-weight: 800;
  color: {ok_fg};
}}

.all-done-card {{
  border-radius: 20px;
  padding: 22px 24px;
  border: 1px solid rgba(34, 197, 94, 0.28);
  background-image: linear-gradient(135deg, rgba(34, 197, 94, 0.13), rgba(59, 130, 246, 0.06));
}}

/* Kafelki kategorii bento */
button.cat-bento {{
  min-height: 116px;
  padding: 20px 22px;
  border-radius: 18px;
  border: 1px solid rgba(255, 255, 255, 0.18);
  color: #ffffff;
  font-weight: 700;
}}

button.cat-bento-0 {{ background-image: linear-gradient(135deg, #ec4899, #8b5cf6); }}
button.cat-bento-1 {{ background-image: linear-gradient(135deg, #f97316, #db2777); }}
button.cat-bento-2 {{ background-image: linear-gradient(135deg, #3b82f6, #0ea5e9); }}
button.cat-bento-3 {{ background-image: linear-gradient(135deg, #6366f1, #312e81); }}
button.cat-bento-4 {{ background-image: linear-gradient(135deg, #14b8a6, #2563eb); }}
button.cat-bento-5 {{ background-image: linear-gradient(135deg, #f97316, #ef4444); }}
button.cat-bento-6 {{ background-image: linear-gradient(135deg, #64748b, #334155); }}
button.cat-bento-7 {{ background-image: linear-gradient(135deg, #10b981, #0d9488); }}

.cat-bento-title {{
  font-size: 20px;
  font-weight: 800;
  color: #ffffff;
}}

.cat-bento-sub {{
  font-size: 12px;
  font-weight: 600;
  color: rgba(255, 255, 255, 0.85);
}}

.cat-featured {{
  border-radius: 20px;
  border: 1px solid rgba(255, 255, 255, 0.14);
  background-image:
    radial-gradient(ellipse 80% 90% at 85% 25%, rgba(168, 85, 247, 0.65), transparent 62%),
    linear-gradient(135deg, #1a0e26 0%, #2e1842 55%, #181a2e 100%);
  padding: 22px 24px;
  color: #ffffff;
}}

.status-dot-ok {{
  color: {ok_fg};
  font-size: 12px;
  font-weight: 600;
}}

.status-dot-offline {{
  color: {warn_fg};
  font-size: 12px;
  font-weight: 600;
}}

/* Szkielet ładowania (nigdy pustego okna) */
.skel-status-pill {{
  background: {glass};
  border: 1px solid {border};
  border-radius: 999px;
  padding: 7px 14px;
}}

.skel-line {{
  background: rgba(255, 255, 255, 0.22);
  border-radius: 999px;
}}

.skel-icon {{
  background: rgba(255, 255, 255, 0.22);
  border-radius: 12px;
}}

.skel-pill {{
  background: rgba(255, 255, 255, 0.28);
  border-radius: 999px;
}}

.skel-line-soft {{
  background: {glass_hover};
  border-radius: 999px;
}}

.skel-icon-soft {{
  background: {glass_hover};
  border-radius: 12px;
}}

.skel-pill-soft {{
  background: {glass};
  border: 1px solid {border};
  border-radius: 999px;
}}

/* DaVinci Resolve Helper */
.davinci-hero {{
  border-radius: 20px;
  border: 1px solid rgba(255, 255, 255, 0.16);
  padding: 22px 26px;
  color: #ffffff;
  background-image:
    radial-gradient(ellipse 80% 95% at 86% 24%, rgba(244, 63, 94, 0.56), transparent 62%),
    radial-gradient(ellipse 65% 85% at 62% 88%, rgba(99, 102, 241, 0.54), transparent 60%),
    linear-gradient(135deg, #101322 0%, #1d1530 55%, #161826 100%);
}}

.davinci-card {{
  background: {glass};
  border: 1px solid {border};
  border-radius: 18px;
  padding: 18px 20px;
}}

.davinci-log {{
  padding: 12px;
  border-radius: 12px;
  background: {shot_bg};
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
