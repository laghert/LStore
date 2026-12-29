//! To, czego nie ma w Calcite: karty polecane i zrzuty ekranu.

use gtk4::gdk;

const CSS: &str = "
.hero { border-radius: 22px; padding: 20px; color: #ffffff; }
.hero .cl-title, .hero .cl-name { color: #ffffff; }
.hero-kicker { font-size: 12px; font-weight: 600; color: rgba(255,255,255,0.85); }
.hero-0 { background: #1f3a5f; }
.hero-1 { background: #4d2a45; }
.shot { border-radius: 14px; background: alpha(currentColor, 0.06); }
button.shot-thumb { padding: 0; border: 2px solid transparent; border-radius: 16px; background: transparent; box-shadow: none; }
button.shot-thumb.active { border-color: @cl_accent; }
.drop-zone { border: 2px dashed alpha(currentColor, 0.25); border-radius: 22px; padding: 28px; }
flowboxchild, gridview.apps > child { border-radius: 10px; padding: 0; }
gridview.apps { background: transparent; }
";

pub fn setup() {
    let Some(display) = gdk::Display::default() else { return };
    calcite::theme::apply(&display, &calcite::theme::user_theme());
    let provider = gtk4::CssProvider::new();
    provider.load_from_string(CSS);
    gtk4::style_context_add_provider_for_display(&display, &provider, gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION);
}
