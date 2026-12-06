use super::config;
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

pub struct Theme {
    pub name: &'static str,
    pub description: &'static str,
    pub json: &'static str,
}

macro_rules! palette {
    ($name:literal,$description:literal,$file:literal) => {
        Theme {
            name: $name,
            description: $description,
            json: include_str!(concat!("./palettes/", $file, ".json")),
        }
    };
}

pub const COMMUNITY_START: usize = 5;
pub const NEW_PALETTES_START: usize = 9;

pub const CATALOG: [Theme; 13] = [
    palette!("Dracula", "Violet accents on cool charcoal", "dracula"),
    palette!(
        "Gruvbox",
        "Earthy browns with warm olive accents",
        "gruvbox"
    ),
    palette!("Everforest", "Soft greens and muted slate", "everforest"),
    palette!(
        "Solarized Dark",
        "Deep teal with blue-green accents",
        "solarized-dark"
    ),
    palette!(
        "Solarized Light",
        "Parchment with teal accents",
        "solarized-light"
    ),
    palette!("Beach Sunset", "Dribbblish: coral rail and amber controls", "dribbblish-sunset"),
    palette!("Nord Dark", "Dribbblish: cool slate with icy blue accents", "dribbblish-nord"),
    palette!("Dribbblish White", "Dribbblish: warm ivory and coral", "dribbblish-white"),
    palette!("Catppuccin Mocha", "Catppuccin for Spicetify: lavender on midnight blue", "catppuccin-mocha"),
    palette!("Sleek RosePine", "Sleek: dusty rose on a plum-black base", "sleek-rosepine"),
    palette!("Ziro Purple Light", "Ziro: clear violet controls on soft lilac", "ziro-purple-light"),
    palette!("Comfy Mist", "Inspired by Comfy: soft teal over cool graphite", "comfy-mist"),
    palette!("AMOLED", "True black with charcoal cards and soft mint accents", "amoled"),
];

pub(crate) fn bundled() -> &'static [(usize, crate::theme::CustomTheme)] {
    static THEMES: std::sync::OnceLock<Vec<(usize, crate::theme::CustomTheme)>> = std::sync::OnceLock::new();
    THEMES.get_or_init(|| CATALOG.iter().enumerate().filter_map(|(index, theme)| {
        let palette = fastframe_theme::parse_palette(theme.json).ok()?;
        Some((index, crate::theme::CustomTheme {
            // This identifier cannot collide with a flat custom-theme filename.
            filename: format!("auxnote-builtin/{}.json", theme.name),
            palette,
        }))
    }).collect())
}

pub(crate) fn named_builtin(filename: &str) -> Option<&'static crate::theme::CustomTheme> {
    if !filename.starts_with("auxnote-builtin/") {
        return None;
    }
    bundled().iter().find_map(|(_, theme)| (theme.filename == filename).then_some(theme))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Palette {
    pub base: String,
    pub colors: BTreeMap<String, String>,
}

pub fn validate(json: &str) -> Result<Palette> {
    let palette: Palette = serde_json::from_str(json)?;
    if !matches!(palette.base.as_str(), "light" | "dark") {
        bail!("Invalid base palette");
    }
    const KEYS: &[&str] = &[
        "window",
        "panel",
        "surface",
        "surface_hover",
        "surface_active",
        "outline",
        "text",
        "secondary",
        "dim",
        "accent",
        "accent_hover",
        "on_accent",
        "danger",
        "warning",
        "overlay",
        "shadow",
        "tint",
    ];
    for (key, value) in &palette.colors {
        if !KEYS.contains(&key.as_str())
            || !value.strip_prefix('#').is_some_and(|s| {
                matches!(s.len(), 6 | 8) && s.bytes().all(|c| c.is_ascii_hexdigit())
            })
        {
            bail!("Invalid theme color: {key}");
        }
    }
    Ok(palette)
}

type Manifest = BTreeMap<PathBuf, String>;
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn filename(theme: &Theme) -> String {
    format!("Extras - {}.json", theme.name)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Available,
    Installed,
    Conflict,
}

pub fn status(theme: &Theme, folder: &Path, manifest: &Path) -> Result<State> {
    let file = folder.join(filename(theme));
    let owned: Manifest = config::read(manifest)?;
    match fs::read(&file) {
        Ok(bytes) => {
            let key = folder.canonicalize()?.join(filename(theme));
            Ok(
                if owned.get(&key).is_some_and(|hash| *hash == digest(&bytes)) {
                    State::Installed
                } else {
                    State::Conflict
                },
            )
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(State::Available),
        Err(error) => Err(error.into()),
    }
}

pub fn install(theme: &Theme, folder: &Path, manifest: &Path) -> Result<()> {
    validate(theme.json)?;
    if status(theme, folder, manifest)? != State::Available {
        bail!("A theme already uses this filename");
    }
    fs::create_dir_all(folder)?;
    let path = folder.canonicalize()?.join(filename(theme));
    let mut owned: Manifest = config::read(manifest)?;
    owned.insert(path.clone(), digest(theme.json.as_bytes()));
    config::atomic(&path, theme.json.as_bytes(), false)?;
    config::save(manifest, &owned).context("Theme created, but ownership could not be recorded")
}

pub fn remove(theme: &Theme, folder: &Path, manifest: &Path) -> Result<()> {
    if status(theme, folder, manifest)? != State::Installed {
        bail!("Only unmodified themes installed by Extras can be removed");
    }
    let path = folder.canonicalize()?.join(filename(theme));
    let mut owned: Manifest = config::read(manifest)?;
    fs::remove_file(&path)?;
    owned.remove(&path);
    config::save(manifest, &owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn auxnote_amoled_restores_true_black_without_a_theme_file() {
        let theme = named_builtin("auxnote-builtin/AMOLED.json").unwrap();
        let black = egui::Color32::BLACK;
        assert!(theme.palette.dark);
        assert!(theme.palette.true_black());
        assert_eq!(theme.palette.window, black);
        assert_eq!(theme.palette.panel, black);
        assert_ne!(theme.palette.surface, black);
    }

    #[test]
    fn auxnote_new_palettes_keep_text_and_state_colors_legible() {
        let luminance = |color: egui::Color32| {
            let linear = |channel: u8| {
                let v = f32::from(channel) / 255.0;
                if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * linear(color.r()) + 0.7152 * linear(color.g()) + 0.0722 * linear(color.b())
        };
        let contrast = |a, b| {
            let (a, b) = (luminance(a), luminance(b));
            (a.max(b) + 0.05) / (a.min(b) + 0.05)
        };
        for (_, theme) in bundled().iter().filter(|(index, _)| *index >= NEW_PALETTES_START) {
            let p = theme.palette;
            for bg in [p.window, p.panel, p.surface, p.surface_hover, p.surface_active] {
                for fg in [p.text, p.secondary, p.dim, p.danger, p.accent] {
                    assert!(contrast(fg, bg) >= 4.5, "{}: {fg:?} on {bg:?}", theme.filename);
                }
            }
            for bg in [p.accent, p.accent_hover] {
                assert!(contrast(p.on_accent, bg) >= 4.5, "{}", theme.filename);
            }
        }
    }
    #[test]
    fn catalog_and_conflict_protection() {
        for theme in &CATALOG {
            validate(theme.json).unwrap();
        }
        assert!(validate(r##"{"base":"dark","colors":{"window":"#xyzxyz"}}"##).is_err());
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join("themes");
        let manifest = tmp.path().join("installed-themes.json");
        let theme = &CATALOG[0];
        install(theme, &folder, &manifest).unwrap();
        assert_eq!(status(theme, &folder, &manifest).unwrap(), State::Installed);
        assert!(install(theme, &folder, &manifest).is_err());
        fs::write(folder.join(filename(theme)), b"edited").unwrap();
        assert_eq!(status(theme, &folder, &manifest).unwrap(), State::Conflict);
        assert!(remove(theme, &folder, &manifest).is_err());
        assert_eq!(fs::read(folder.join(filename(theme))).unwrap(), b"edited");
        fs::write(folder.join(filename(theme)), theme.json).unwrap();
        remove(theme, &folder, &manifest).unwrap();
        assert_eq!(status(theme, &folder, &manifest).unwrap(), State::Available);
    }
}
