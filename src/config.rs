use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::layout::{Action, GapConfig};

const DEFAULT_CONFIG_TOML: &str = include_str!("../config.toml");

// Win32 RegisterHotKey modifier flags
pub const MOD_ALT: u32 = 0x0001;
pub const MOD_CONTROL: u32 = 0x0002;
pub const MOD_SHIFT: u32 = 0x0004;
pub const MOD_WIN: u32 = 0x0008;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HotkeyBinding {
    pub modifiers: u32,
    pub vk: u32,
}

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub gap: GapConfig,
    pub bindings: Vec<(Action, HotkeyBinding)>,
    pub path: Option<PathBuf>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    #[serde(default)]
    gap: RawGap,
    #[serde(default)]
    hotkeys: RawHotkeys,
}

#[derive(Debug, Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RawGap {
    #[serde(default)]
    outer: i32,
    #[serde(default)]
    inner: i32,
}

#[derive(Debug, Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RawHotkeys {
    #[serde(default)]
    left_half: String,
    #[serde(default)]
    right_half: String,
    #[serde(default)]
    left_third: String,
    #[serde(default)]
    center_third: String,
    #[serde(default)]
    right_third: String,
    #[serde(default)]
    left_two_thirds: String,
    #[serde(default)]
    right_two_thirds: String,
    #[serde(default)]
    left_nine_tenths: String,
    #[serde(default)]
    right_nine_tenths: String,
    #[serde(default)]
    left_tenth: String,
    #[serde(default)]
    right_tenth: String,
    #[serde(default)]
    center: String,
    #[serde(default)]
    maximize: String,
}

/// Resolves the config file path:
/// 1. `<exe_dir>/config.toml` if it exists
/// 2. `%APPDATA%/win-rect/config.toml` if it exists
/// 3. Creates `<exe_dir>/config.toml` (or `%APPDATA%/win-rect/config.toml` if `<exe_dir>` is not writable)
pub fn resolve_or_create_config_path() -> Option<PathBuf> {
    let exe_config = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|dir| dir.join("config.toml")));

    if let Some(ref p) = exe_config {
        if p.exists() {
            return Some(p.clone());
        }
    }

    let appdata_config = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .map(|dir| dir.join("win-rect").join("config.toml"));

    if let Some(ref p) = appdata_config {
        if p.exists() {
            return Some(p.clone());
        }
    }

    if let Some(ref p) = exe_config {
        if fs::write(p, DEFAULT_CONFIG_TOML).is_ok() {
            return Some(p.clone());
        }
    }

    if let Some(ref p) = appdata_config {
        if let Some(parent) = p.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if fs::write(p, DEFAULT_CONFIG_TOML).is_ok() {
            return Some(p.clone());
        }
    }

    None
}

pub fn load_config() -> Result<AppConfig, String> {
    let path = resolve_or_create_config_path();
    let content = match &path {
        Some(p) => read_config_file(p)?,
        None => DEFAULT_CONFIG_TOML.to_string(),
    };

    let mut cfg = parse_config_str(&content)?;
    cfg.path = path;
    Ok(cfg)
}

fn read_config_file(path: &Path) -> Result<String, String> {
    fs::read_to_string(path)
        .map_err(|e| format!("Failed to read config '{}': {}", path.display(), e))
}

pub fn parse_config_str(content: &str) -> Result<AppConfig, String> {
    let raw: RawConfig =
        toml::from_str(content).map_err(|e| format!("Invalid TOML in config.toml: {e}"))?;

    let gap = GapConfig {
        outer: raw.gap.outer,
        inner: raw.gap.inner,
    };

    let entries = [
        (Action::LeftHalf, raw.hotkeys.left_half.as_str()),
        (Action::RightHalf, raw.hotkeys.right_half.as_str()),
        (Action::LeftThird, raw.hotkeys.left_third.as_str()),
        (Action::CenterThird, raw.hotkeys.center_third.as_str()),
        (Action::RightThird, raw.hotkeys.right_third.as_str()),
        (Action::LeftTwoThirds, raw.hotkeys.left_two_thirds.as_str()),
        (Action::RightTwoThirds, raw.hotkeys.right_two_thirds.as_str()),
        (
            Action::LeftNineTenths,
            raw.hotkeys.left_nine_tenths.as_str(),
        ),
        (
            Action::RightNineTenths,
            raw.hotkeys.right_nine_tenths.as_str(),
        ),
        (Action::LeftTenth, raw.hotkeys.left_tenth.as_str()),
        (Action::RightTenth, raw.hotkeys.right_tenth.as_str()),
        (Action::Center, raw.hotkeys.center.as_str()),
        (Action::Maximize, raw.hotkeys.maximize.as_str()),
    ];

    let mut bindings = Vec::new();
    for (action, spec) in entries {
        if let Some(binding) = parse_hotkey(spec)? {
            bindings.push((action, binding));
        }
    }

    Ok(AppConfig {
        gap,
        bindings,
        path: None,
    })
}

pub fn parse_hotkey(spec: &str) -> Result<Option<HotkeyBinding>, String> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }

    let mut modifiers = 0u32;
    let mut vk: Option<u32> = None;

    for raw_part in trimmed.split('+') {
        let part = raw_part.trim();
        if part.is_empty() {
            return Err(format!("Empty key token in hotkey '{spec}'"));
        }

        let lower = part.to_ascii_lowercase();
        match lower.as_str() {
            "ctrl" | "control" => modifiers |= MOD_CONTROL,
            "alt" => modifiers |= MOD_ALT,
            "shift" => modifiers |= MOD_SHIFT,
            "win" | "super" | "meta" => modifiers |= MOD_WIN,
            _ => {
                if vk.is_some() {
                    return Err(format!("Multiple non-modifier keys in hotkey '{spec}'"));
                }
                vk = Some(parse_virtual_key(&lower).ok_or_else(|| {
                    format!("Unknown key '{part}' in hotkey '{spec}'")
                })?);
            }
        }
    }

    let vk = vk.ok_or_else(|| format!("Missing key in hotkey '{spec}'"))?;
    Ok(Some(HotkeyBinding { modifiers, vk }))
}

fn parse_virtual_key(lower: &str) -> Option<u32> {
    match lower {
        "left" => Some(0x25),      // VK_LEFT
        "up" => Some(0x26),        // VK_UP
        "right" => Some(0x27),     // VK_RIGHT
        "down" => Some(0x28),      // VK_DOWN
        "enter" | "return" => Some(0x0D), // VK_RETURN
        "space" => Some(0x20),     // VK_SPACE
        "tab" => Some(0x09),       // VK_TAB
        "esc" | "escape" => Some(0x1B), // VK_ESCAPE
        "backspace" | "bs" => Some(0x08), // VK_BACK
        "delete" | "del" => Some(0x2E),   // VK_DELETE
        "insert" | "ins" => Some(0x2D),   // VK_INSERT
        "home" => Some(0x24),      // VK_HOME
        "end" => Some(0x23),       // VK_END
        "pageup" | "pgup" => Some(0x21),   // VK_PRIOR
        "pagedown" | "pgdn" => Some(0x22), // VK_NEXT
        ";" | "semicolon" => Some(0xBA),   // VK_OEM_1
        "=" | "equal" | "plus" => Some(0xBB), // VK_OEM_PLUS
        "," | "comma" => Some(0xBC),       // VK_OEM_COMMA
        "-" | "minus" => Some(0xBD),       // VK_OEM_MINUS
        "." | "period" => Some(0xBE),      // VK_OEM_PERIOD
        "/" | "slash" => Some(0xBF),       // VK_OEM_2
        "`" | "grave" => Some(0xC0),       // VK_OEM_3
        "[" | "lbracket" => Some(0xDB),    // VK_OEM_4
        "\\" | "backslash" => Some(0xDC),  // VK_OEM_5
        "]" | "rbracket" => Some(0xDD),    // VK_OEM_6
        "'" | "quote" => Some(0xDE),       // VK_OEM_7
        _ => {
            if lower.len() == 1 {
                let b = lower.as_bytes()[0];
                if b.is_ascii_lowercase() {
                    return Some((b - b'a' + b'A') as u32);
                }
                if b.is_ascii_digit() {
                    return Some(b as u32);
                }
            }
            if let Some(rest) = lower.strip_prefix('f') {
                if let Ok(num) = rest.parse::<u32>() {
                    if (1..=24).contains(&num) {
                        return Some(0x70 + (num - 1)); // VK_F1..VK_F24
                    }
                }
            }
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_default_config() {
        let cfg = parse_config_str(DEFAULT_CONFIG_TOML).expect("default config should parse");
        assert_eq!(cfg.gap, GapConfig { outer: 0, inner: 0 });
        assert_eq!(cfg.bindings.len(), 13);
        assert!(cfg.bindings.contains(&(
            Action::LeftNineTenths,
            HotkeyBinding {
                modifiers: MOD_CONTROL | MOD_ALT,
                vk: b'W' as u32,
            }
        )));
        assert!(cfg.bindings.contains(&(
            Action::RightNineTenths,
            HotkeyBinding {
                modifiers: MOD_CONTROL | MOD_ALT,
                vk: b'Y' as u32,
            }
        )));
        assert!(cfg.bindings.contains(&(
            Action::LeftTenth,
            HotkeyBinding {
                modifiers: MOD_CONTROL | MOD_ALT,
                vk: b'S' as u32,
            }
        )));
        assert!(cfg.bindings.contains(&(
            Action::RightTenth,
            HotkeyBinding {
                modifiers: MOD_CONTROL | MOD_ALT,
                vk: b'H' as u32,
            }
        )));
    }

    #[test]
    fn parses_legacy_config_without_nine_one_keys() {
        let legacy = r#"
[gap]
outer = 4
inner = 6

[hotkeys]
left_half        = "Ctrl+Alt+Left"
right_half       = "Ctrl+Alt+Right"
left_third       = "Ctrl+Alt+D"
center_third     = "Ctrl+Alt+F"
right_third      = "Ctrl+Alt+G"
left_two_thirds  = "Ctrl+Alt+E"
right_two_thirds = "Ctrl+Alt+T"
center           = "Ctrl+Alt+C"
maximize         = "Ctrl+Alt+Enter"
"#;
        let cfg = parse_config_str(legacy).expect("legacy config should parse without error");
        assert_eq!(cfg.gap, GapConfig { outer: 4, inner: 6 });
        assert_eq!(cfg.bindings.len(), 9);
    }

    #[test]
    fn empty_hotkey_disables_action() {
        assert_eq!(parse_hotkey("").unwrap(), None);
        assert_eq!(parse_hotkey("   ").unwrap(), None);
    }

    #[test]
    fn parses_modifiers_and_keys() {
        assert_eq!(
            parse_hotkey("Ctrl+Alt+Left").unwrap(),
            Some(HotkeyBinding {
                modifiers: MOD_CONTROL | MOD_ALT,
                vk: 0x25,
            })
        );
        assert_eq!(
            parse_hotkey("win + shift + f12").unwrap(),
            Some(HotkeyBinding {
                modifiers: MOD_WIN | MOD_SHIFT,
                vk: 0x7B,
            })
        );
    }

    #[test]
    fn rejects_invalid_hotkey() {
        assert!(parse_hotkey("Ctrl+Alt").is_err());
        assert!(parse_hotkey("Ctrl+UnknownKey").is_err());
        assert!(parse_hotkey("Ctrl+A+B").is_err());
    }

    #[test]
    fn rejects_unknown_config_keys() {
        // Typo in a hotkey name must be reported, not silently disable the action
        let err = parse_config_str("[hotkeys]\nleft_halff = \"Ctrl+Alt+Left\"\n").unwrap_err();
        assert!(err.contains("left_halff"), "unexpected error: {err}");

        assert!(parse_config_str("[gap]\noutr = 4\n").is_err());
        assert!(parse_config_str("[gapp]\nouter = 4\n").is_err());
    }

    #[test]
    fn omitted_sections_use_defaults() {
        let cfg = parse_config_str("").unwrap();
        assert_eq!(cfg.gap, GapConfig::default());
        assert!(cfg.bindings.is_empty());
    }
}
