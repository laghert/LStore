use crate::models::{AppSummary, Platform};

pub const CATEGORIES: &[&str] = &[
    "Wszystkie",
    "Audio i Wideo",
    "Grafika i 3D",
    "Komunikatory",
    "Narzędzia i Sieć",
    "Rozrywka i Nauka",
];

/// Stabilny wybór redakcji na karuzelę "Polecane" na ekranie głównym.
pub fn get_featured() -> Vec<AppSummary> {
    let all = get_curated_today();
    all.into_iter().take(2).collect()
}

pub fn get_curated_today() -> Vec<AppSummary> {
    vec![
        app("org.videolan.VLC", "VLC Media Player", "Legenda odtwarzania wideo i muzyki dla każdego formatu", "VideoLAN Organization", "https://dl.flathub.org/media/org/videolan/VLC/34e7c2b6a026c5c290606225a84582d3/icons/128x128/org.videolan.VLC.png", 4.9, "6,1 mln pobrań", "Audio i Wideo", true),
        app("com.spotify.Client", "Spotify", "Miliony utworów, playlisty i albumy na wyciągnięcie ręki", "Spotify AB", "https://dl.flathub.org/media/com/spotify/Client/9b0b3ff25afbc0e9e4fd4a2f23957d9a/icons/128x128/com.spotify.Client.png", 4.6, "5,2 mln pobrań", "Audio i Wideo", false),
        app("org.blender.Blender", "Blender 3D", "Profesjonalny pakiet modelowania 3D, animacji i efektów VFX", "Blender Foundation", "https://dl.flathub.org/media/org/blender/Blender/c6b07403115901571923d99f1b725b0e/icons/128x128/org.blender.Blender.png", 4.9, "1,8 mln pobrań", "Grafika i 3D", false),
        app("com.discordapp.Discord", "Discord", "Rozmowy głosowe, wideo i czaty społeczności", "Discord Inc.", "https://dl.flathub.org/media/com/discordapp/Discord/3b5c1e2e2b6e5dcb1bbce0af154b1c67/icons/128x128/com.discordapp.Discord.png", 4.5, "4,8 mln pobrań", "Komunikatory", false),
        app("org.gimp.GIMP", "GIMP Image Editor", "Zaawansowana edycja i retusz grafiki rastrowej", "The GIMP Team", "https://dl.flathub.org/media/org/gimp/GIMP/95e6d7d59d33a0f9364535dbe023d807/icons/128x128/org.gimp.GIMP.png", 4.6, "4,2 mln pobrań", "Grafika i 3D", true),
        app("org.kde.krita", "Krita Studio", "Cyfrowe malarstwo i szkicowanie zoptymalizowane pod dotyk i piórko", "Krita Foundation", "https://dl.flathub.org/media/org/kde/krita/7dcfc786a3bcfd600643763f044bb775/icons/128x128/org.kde.krita.png", 4.8, "890 tys. pobrań", "Grafika i 3D", true),
        app("com.obsproject.Studio", "OBS Studio", "Profesjonalne nagrywanie ekranu i streaming wideo", "OBS Project", "https://dl.flathub.org/media/com/obsproject/Studio/b24d8f7f7f9672e48342e70759b01e5e/icons/128x128/com.obsproject.Studio.png", 4.9, "2,4 mln pobrań", "Audio i Wideo", false),
        app("org.telegram.desktop", "Telegram Desktop", "Błyskawiczny, bezpieczny komunikator z synchronizacją w chmurze", "Telegram FZ-LLC", "https://dl.flathub.org/media/org/telegram/desktop/0477faef98bba31f7de7ec0031eb1e57/icons/128x128/org.telegram.desktop.png", 4.8, "3,5 mln pobrań", "Komunikatory", true),
        app("org.mozilla.firefox", "Firefox Web Browser", "Szybka, niezależna przeglądarka internetowa dbająca o prywatność", "Mozilla", "https://dl.flathub.org/media/icons/128x128/org.mozilla.firefox.png", 4.7, "5,8 mln pobrań", "Narzędzia i Sieć", true),
        app("org.libreoffice.LibreOffice", "LibreOffice", "Kompletny pakiet biurowy: dokumenty, arkusze i prezentacje", "The Document Foundation", "https://dl.flathub.org/media/icons/128x128/org.libreoffice.LibreOffice.png", 4.8, "4,9 mln pobrań", "Narzędzia i Sieć", true),
    ]
}

pub fn get_curated_linux() -> Vec<AppSummary> {
    get_curated_today()
}

#[allow(clippy::too_many_arguments)]
fn app(
    id: &str,
    name: &str,
    summary: &str,
    developer: &str,
    icon_url: &str,
    rating: f32,
    installs: &str,
    category: &str,
    supports_arm64: bool,
) -> AppSummary {
    AppSummary {
        id: id.to_string(),
        name: name.to_string(),
        summary: summary.to_string(),
        developer: developer.to_string(),
        icon_url: icon_url.to_string(),
        platform: Platform::Flatpak,
        rating: Some(rating),
        rating_count: Some("Flathub".to_string()),
        installs_display: Some(installs.to_string()),
        supports_arm64,
        category: Some(category.to_string()),
        verified: true,
    }
}
