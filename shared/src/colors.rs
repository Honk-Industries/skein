//! Authoritative model accent colors (sRGB and Display P3), alias resolution and terminal
//! fallbacks.
//!
//! Each model entry stores its exact sRGB value and, when defined, its Display P3 hex and channel
//! values. Accent colors identify models across pickers, conversations, subagents, background work
//! and usage views without displacing thread identity (`Yarn`) or status cues (`Need`, `Bad`,
//! `Good`). Information is never conveyed by color alone.

use std::sync::OnceLock;

/// An 8-bit sRGB color.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
}

/// Exact Display P3 specification for a model accent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DisplayP3 {
    pub hex: &'static str,
    pub channels: (f32, f32, f32),
}

/// Authoritative model accents supported by Skein.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ModelAccent {
    Gpt63Astra,
    Gpt62Sol,
    Gpt6Luna,
    DeepSeek,
    GptAda,
    AnthropicClaude,
    Gemini4Helium,
    Gemini4Neon,
    Gemini4Carbon,
    Gemini4Hydrogen,
    Gemini4Argon,
    Mistral5Nano,
    Mistral5Flash,
    Inkling,
    InklingSmall,
    Inkling2Small,
    Afm3Core,
    Afm3CoreAdvanced,
    Afm3Cloud,
    Afm3CloudPro,
    Adm3Cloud,
}

/// Complete color specification for one model family or variant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModelColorSpec {
    pub accent: ModelAccent,
    pub display_name: &'static str,
    pub srgb_hex: &'static str,
    pub srgb: Rgb,
    pub display_p3: Option<DisplayP3>,
}

/// Authoritative sRGB and Display P3 palette for all known models.
pub const MODEL_COLORS: &[ModelColorSpec] = &[
    ModelColorSpec {
        accent: ModelAccent::Gpt63Astra,
        display_name: "GPT-6.3 Astra",
        srgb_hex: "#6461D0",
        srgb: Rgb::new(0x64, 0x61, 0xD0),
        display_p3: Some(DisplayP3 {
            hex: "#6361C9",
            channels: (0.39, 0.38, 0.79),
        }),
    },
    ModelColorSpec {
        accent: ModelAccent::Gpt62Sol,
        display_name: "GPT-6.2 Sol",
        srgb_hex: "#FBAF00",
        srgb: Rgb::new(0xFB, 0xAF, 0x00),
        display_p3: Some(DisplayP3 {
            hex: "#F0B33D",
            channels: (0.94, 0.70, 0.24),
        }),
    },
    ModelColorSpec {
        accent: ModelAccent::Gpt6Luna,
        display_name: "GPT-6 Luna",
        srgb_hex: "#B6CDE3",
        srgb: Rgb::new(0xB6, 0xCD, 0xE3),
        display_p3: Some(DisplayP3 {
            hex: "#BACCE0",
            channels: (0.73, 0.80, 0.88),
        }),
    },
    ModelColorSpec {
        accent: ModelAccent::DeepSeek,
        display_name: "DeepSeek",
        srgb_hex: "#4D6BFE",
        srgb: Rgb::new(0x4D, 0x6B, 0xFE),
        display_p3: Some(DisplayP3 {
            hex: "#536AF5",
            channels: (0.326661, 0.416341, 0.961355),
        }),
    },
    ModelColorSpec {
        accent: ModelAccent::GptAda,
        display_name: "GPT-Ada",
        srgb_hex: "#389C78",
        srgb: Rgb::new(0x38, 0x9C, 0x78),
        display_p3: None,
    },
    ModelColorSpec {
        accent: ModelAccent::AnthropicClaude,
        display_name: "Anthropic / Claude",
        srgb_hex: "#D97757",
        srgb: Rgb::new(0xD9, 0x77, 0x57),
        display_p3: Some(DisplayP3 {
            hex: "#CC7C5E",
            channels: (0.799768, 0.486082, 0.368715),
        }),
    },
    ModelColorSpec {
        accent: ModelAccent::Gemini4Helium,
        display_name: "Gemini 4 Helium",
        srgb_hex: "#F28DA8",
        srgb: Rgb::new(0xF2, 0x8D, 0xA8),
        display_p3: Some(DisplayP3 {
            hex: "#E492A8",
            channels: (0.895009, 0.572137, 0.658378),
        }),
    },
    ModelColorSpec {
        accent: ModelAccent::Gemini4Neon,
        display_name: "Gemini 4 Neon",
        srgb_hex: "#F04444",
        srgb: Rgb::new(0xF0, 0x44, 0x44),
        display_p3: Some(DisplayP3 {
            hex: "#DE524C",
            channels: (0.868721, 0.322376, 0.296879),
        }),
    },
    ModelColorSpec {
        accent: ModelAccent::Gemini4Carbon,
        display_name: "Gemini 4 Carbon",
        srgb_hex: "#68747D",
        srgb: Rgb::new(0x68, 0x74, 0x7D),
        display_p3: Some(DisplayP3 {
            hex: "#6A747C",
            channels: (0.416682, 0.453437, 0.486477),
        }),
    },
    ModelColorSpec {
        accent: ModelAccent::Gemini4Hydrogen,
        display_name: "Gemini 4 Hydrogen",
        srgb_hex: "#BA477E",
        srgb: Rgb::new(0xBA, 0x47, 0x7E),
        display_p3: Some(DisplayP3 {
            hex: "#AC4F7C",
            channels: (0.676341, 0.307911, 0.487795),
        }),
    },
    ModelColorSpec {
        accent: ModelAccent::Gemini4Argon,
        display_name: "Gemini 4 Argon",
        srgb_hex: "#9375D4",
        srgb: Rgb::new(0x93, 0x75, 0xD4),
        display_p3: Some(DisplayP3 {
            hex: "#8E76CE",
            channels: (0.557855, 0.463345, 0.807913),
        }),
    },
    ModelColorSpec {
        accent: ModelAccent::Mistral5Nano,
        display_name: "Mistral 5 Nano",
        srgb_hex: "#76B900",
        srgb: Rgb::new(0x76, 0xB9, 0x00),
        display_p3: Some(DisplayP3 {
            hex: "#85B737",
            channels: (0.522165, 0.718685, 0.215728),
        }),
    },
    ModelColorSpec {
        accent: ModelAccent::Mistral5Flash,
        display_name: "Mistral 5 Flash",
        srgb_hex: "#FF8204",
        srgb: Rgb::new(0xFF, 0x82, 0x04),
        display_p3: Some(DisplayP3 {
            hex: "#EF8934",
            channels: (0.936745, 0.536123, 0.203951),
        }),
    },
    ModelColorSpec {
        accent: ModelAccent::Inkling,
        display_name: "Inkling",
        srgb_hex: "#586F86",
        srgb: Rgb::new(0x58, 0x6F, 0x86),
        display_p3: Some(DisplayP3 {
            hex: "#5D6E84",
            channels: (0.363139, 0.432666, 0.517131),
        }),
    },
    ModelColorSpec {
        accent: ModelAccent::InklingSmall,
        display_name: "Inkling Small",
        srgb_hex: "#8BA6B8",
        srgb: Rgb::new(0x8B, 0xA6, 0xB8),
        display_p3: Some(DisplayP3 {
            hex: "#90A5B6",
            channels: (0.565770, 0.647817, 0.714180),
        }),
    },
    ModelColorSpec {
        accent: ModelAccent::Inkling2Small,
        display_name: "Inkling 2 Small",
        srgb_hex: "#20A2A6",
        srgb: Rgb::new(0x20, 0xA2, 0xA6),
        display_p3: Some(DisplayP3 {
            hex: "#4EA0A4",
            channels: (0.305566, 0.626042, 0.644992),
        }),
    },
    ModelColorSpec {
        accent: ModelAccent::Afm3Core,
        display_name: "AFM 3 Core",
        srgb_hex: "#A1A1A6",
        srgb: Rgb::new(0xA1, 0xA1, 0xA6),
        display_p3: Some(DisplayP3 {
            hex: "#A1A1A6",
            channels: (0.631373, 0.631373, 0.649257),
        }),
    },
    ModelColorSpec {
        accent: ModelAccent::Afm3CoreAdvanced,
        display_name: "AFM 3 Core Advanced",
        srgb_hex: "#B6A48D",
        srgb: Rgb::new(0xB6, 0xA4, 0x8D),
        display_p3: Some(DisplayP3 {
            hex: "#B3A590",
            channels: (0.701861, 0.645642, 0.563311),
        }),
    },
    ModelColorSpec {
        accent: ModelAccent::Afm3Cloud,
        display_name: "AFM 3 Cloud",
        srgb_hex: "#56B4D3",
        srgb: Rgb::new(0x56, 0xB4, 0xD3),
        display_p3: Some(DisplayP3 {
            hex: "#6FB2D0",
            channels: (0.433499, 0.697439, 0.813955),
        }),
    },
    ModelColorSpec {
        accent: ModelAccent::Afm3CloudPro,
        display_name: "AFM 3 Cloud Pro",
        srgb_hex: "#A66CDD",
        srgb: Rgb::new(0xA6, 0x6C, 0xDD),
        display_p3: Some(DisplayP3 {
            hex: "#9E6FD6",
            channels: (0.618237, 0.433592, 0.841033),
        }),
    },
    ModelColorSpec {
        accent: ModelAccent::Adm3Cloud,
        display_name: "ADM 3 Cloud (Image)",
        srgb_hex: "#E88A6D",
        srgb: Rgb::new(0xE8, 0x8A, 0x6D),
        display_p3: Some(DisplayP3 {
            hex: "#DB8E73",
            channels: (0.859056, 0.558747, 0.450963),
        }),
    },
];

impl ModelAccent {
    /// Look up the authoritative sRGB and Display P3 specification for this accent.
    pub fn spec(self) -> &'static ModelColorSpec {
        for spec in MODEL_COLORS {
            if spec.accent == self {
                return spec;
            }
        }
        unreachable!("every ModelAccent variant is present in MODEL_COLORS")
    }

    pub fn srgb(self) -> Rgb {
        self.spec().srgb
    }

    pub fn display_p3(self) -> Option<DisplayP3> {
        self.spec().display_p3
    }
}

/// Terminal color capability level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorMode {
    None,
    Ansi256,
    TrueColor,
}

/// Terminal background polarity used for contrast-safe legibility adjustments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Background {
    Dark,
    Light,
    Unknown,
}

impl ColorMode {
    /// Detect terminal color support from environment variables while honoring `NO_COLOR` and
    /// `TERM=dumb`.
    pub fn detect(tty: bool) -> Self {
        let var = |key: &str| std::env::var(key).ok().filter(|value| !value.is_empty());
        let term = var("TERM");
        let is_dumb = term.as_deref().is_none_or(|value| value == "dumb");
        if !tty || is_dumb || var("NO_COLOR").is_some() {
            return Self::None;
        }
        if let Some(colorterm) = var("COLORTERM") {
            let lower = colorterm.to_ascii_lowercase();
            if lower.contains("truecolor") || lower.contains("24bit") {
                return Self::TrueColor;
            }
        }
        if let Some(term_name) = term {
            let lower = term_name.to_ascii_lowercase();
            if lower.contains("direct") || lower.contains("truecolor") {
                return Self::TrueColor;
            }
        }
        if let Some(program) = var("TERM_PROGRAM") {
            let lower = program.to_ascii_lowercase();
            if matches!(
                lower.as_str(),
                "ghostty" | "iterm.app" | "wezterm" | "alacritty" | "kitty"
            ) {
                return Self::TrueColor;
            }
        }
        Self::Ansi256
    }
}

impl Background {
    /// Detect terminal background polarity from `SKEIN_THEME` or `COLORFGBG`.
    /// Returns `Background::Unknown` when neither is set so colors stay legible on both themes.
    pub fn detect() -> Self {
        if let Ok(theme) = std::env::var("SKEIN_THEME") {
            match theme.trim().to_ascii_lowercase().as_str() {
                "light" => return Self::Light,
                "dark" => return Self::Dark,
                _ => {}
            }
        }
        if let Ok(colorfgbg) = std::env::var("COLORFGBG") {
            if let Some(bg_str) = colorfgbg.rsplit(';').next() {
                if let Ok(bg_code) = bg_str.trim().parse::<u8>() {
                    // Standard ANSI/rxvt convention: 0..=6 and 8 are dark; 7 and 9..=15 are light.
                    return if bg_code == 7 || (9..=15).contains(&bg_code) {
                        Self::Light
                    } else {
                        Self::Dark
                    };
                }
            }
        }
        Self::Unknown
    }
}

/// Resolve a model name, provider-prefixed model ID, route label, or alias to its accent.
///
/// Strips trailing route details (` · ...`, `, ...`), a provider pin (`@provider`) and an effort
/// suffix (`:high`), then strips provider namespaces (`openai/`, `anthropic/`, `google/`,
/// `~google/` and others) before matching specific variants ahead of broader families.
pub fn resolve_model_accent(identifier: &str) -> Option<ModelAccent> {
    let before_bullet = identifier
        .split_once(" · ")
        .map_or(identifier, |(head, _)| head);
    let head = before_bullet
        .split_once(',')
        .map_or(before_bullet, |(name, _)| name)
        .trim();
    if head.is_empty() {
        return None;
    }

    // Strip a provider pin (`@deepinfra/fp8`) and an effort suffix (`:high`).
    let without_pin = head.split_once('@').map_or(head, |(name, _)| name).trim();
    let without_suffix = without_pin
        .split_once(':')
        .map_or(without_pin, |(name, _)| name)
        .trim();

    // Split optional provider prefix (`openrouter/google/gemini-4-neon` -> provider + model).
    let lowered = without_suffix.to_ascii_lowercase();
    let mut segments: Vec<&str> = lowered
        .split('/')
        .map(|segment| segment.trim_start_matches('~'))
        .filter(|segment| !segment.is_empty())
        .collect();
    if segments.first() == Some(&"openrouter") {
        segments.remove(0);
    }

    let (provider_prefix, model_part) = match segments.as_slice() {
        [] => return None,
        [only] => (None, *only),
        [provider, rest @ ..] => (Some(*provider), rest[rest.len() - 1]),
    };

    let tokens = tokenize(model_part);
    if tokens.is_empty() {
        return None;
    }

    // Specific model variants take precedence over broader family aliases.
    if let Some(accent) = match_tokens(&tokens, provider_prefix) {
        return Some(accent);
    }

    // Fall back to explicit provider namespace only for single-family providers.
    match provider_prefix {
        Some("anthropic") => Some(ModelAccent::AnthropicClaude),
        Some("deepseek") => Some(ModelAccent::DeepSeek),
        _ => None,
    }
}

/// Resolve the accent for a route by preferring the explicit model ID and falling back to the route
/// alias.
pub fn resolve_route_accent(route_name: &str, model_name: &str) -> Option<ModelAccent> {
    resolve_model_accent(model_name).or_else(|| resolve_model_accent(route_name))
}

fn tokenize(text: &str) -> Vec<&str> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
        .collect()
}

fn has_token(tokens: &[&str], needle: &str) -> bool {
    tokens.contains(&needle)
}

fn match_tokens(tokens: &[&str], provider: Option<&str>) -> Option<ModelAccent> {
    let is_openai = provider.is_none() || provider == Some("openai") || has_token(tokens, "gpt");
    let is_anthropic =
        provider.is_none() || provider == Some("anthropic") || has_token(tokens, "claude");
    let is_google = provider.is_none() || provider == Some("google") || has_token(tokens, "gemini");

    // OpenAI / GPT models (short aliases apply without a conflicting third-party provider prefix).
    if is_openai {
        if has_token(tokens, "astra") {
            return Some(ModelAccent::Gpt63Astra);
        }
        if has_token(tokens, "sol") {
            return Some(ModelAccent::Gpt62Sol);
        }
        if has_token(tokens, "luna") {
            return Some(ModelAccent::Gpt6Luna);
        }
        if has_token(tokens, "ada") {
            return Some(ModelAccent::GptAda);
        }
    }

    // DeepSeek family.
    if tokens.iter().any(|t| t.starts_with("deepseek")) {
        return Some(ModelAccent::DeepSeek);
    }

    // Anthropic / Claude family and subscription short aliases.
    if has_token(tokens, "claude")
        || has_token(tokens, "anthropic")
        || (is_anthropic
            && (has_token(tokens, "opus")
                || has_token(tokens, "sonnet")
                || has_token(tokens, "haiku")))
    {
        return Some(ModelAccent::AnthropicClaude);
    }

    // Gemini 4 elements.
    if is_google {
        if has_token(tokens, "helium") {
            return Some(ModelAccent::Gemini4Helium);
        }
        if has_token(tokens, "neon") {
            return Some(ModelAccent::Gemini4Neon);
        }
        if has_token(tokens, "carbon") {
            return Some(ModelAccent::Gemini4Carbon);
        }
        if has_token(tokens, "hydrogen") {
            return Some(ModelAccent::Gemini4Hydrogen);
        }
        if has_token(tokens, "argon") {
            return Some(ModelAccent::Gemini4Argon);
        }
    }

    // Mistral 5 variants.
    if has_token(tokens, "mistral") || provider == Some("mistral") || provider == Some("mistralai")
    {
        if has_token(tokens, "nano") {
            return Some(ModelAccent::Mistral5Nano);
        }
        if has_token(tokens, "flash") {
            return Some(ModelAccent::Mistral5Flash);
        }
    }

    // Inkling family (most specific first).
    if has_token(tokens, "inkling") {
        if has_token(tokens, "2") && has_token(tokens, "small") {
            return Some(ModelAccent::Inkling2Small);
        }
        if has_token(tokens, "small") {
            return Some(ModelAccent::InklingSmall);
        }
        return Some(ModelAccent::Inkling);
    }

    // Apple Foundation Models (AFM 3 / ADM 3, most specific first).
    if has_token(tokens, "adm")
        && (has_token(tokens, "cloud") || has_token(tokens, "3") || has_token(tokens, "image"))
    {
        return Some(ModelAccent::Adm3Cloud);
    }
    if has_token(tokens, "afm") {
        if has_token(tokens, "cloud") {
            if has_token(tokens, "pro") {
                return Some(ModelAccent::Afm3CloudPro);
            }
            return Some(ModelAccent::Afm3Cloud);
        }
        if has_token(tokens, "core") {
            if has_token(tokens, "advanced") {
                return Some(ModelAccent::Afm3CoreAdvanced);
            }
            return Some(ModelAccent::Afm3Core);
        }
    }

    None
}

// ---- contrast & terminal rendering ----

const DARK_BG: Rgb = Rgb::new(0x12, 0x12, 0x12);
const LIGHT_BG: Rgb = Rgb::new(0xFF, 0xFF, 0xFF);

fn linearize_channel(channel: u8) -> f64 {
    let srgb = f64::from(channel) / 255.0;
    if srgb <= 0.04045 {
        srgb / 12.92
    } else {
        ((srgb + 0.055) / 1.055).powf(2.4)
    }
}

/// WCAG 2.1 relative luminance in `[0.0, 1.0]`.
pub fn relative_luminance(color: Rgb) -> f64 {
    0.2126 * linearize_channel(color.r)
        + 0.7152 * linearize_channel(color.g)
        + 0.0722 * linearize_channel(color.b)
}

/// WCAG 2.1 contrast ratio in `[1.0, 21.0]`.
pub fn contrast_ratio(a: Rgb, b: Rgb) -> f64 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (lighter, darker) = if la >= lb { (la, lb) } else { (lb, la) };
    (lighter + 0.05) / (darker + 0.05)
}

fn blend_toward(color: Rgb, target: Rgb, factor: f64) -> Rgb {
    let mix = |a: u8, b: u8| -> u8 {
        ((f64::from(a) * (1.0 - factor)) + (f64::from(b) * factor))
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Rgb::new(
        mix(color.r, target.r),
        mix(color.g, target.g),
        mix(color.b, target.b),
    )
}

/// Adjust `color` only when necessary so text stays legible against `background`.
///
/// - On dark backgrounds, lifts dark accents toward `#FFFFFF` until contrast >= 4.5.
/// - On light backgrounds, deepens pale accents toward `#121212` until contrast >= 4.5.
/// - When background polarity is unknown, balances extreme light or dark accents so they remain
///   readable on both dark and light terminals (>= 3.0 against both references).
pub fn legible_srgb(color: Rgb, background: Background) -> Rgb {
    match background {
        Background::Dark => {
            if contrast_ratio(color, DARK_BG) >= 4.5 {
                return color;
            }
            for step in 1..=20 {
                let candidate = blend_toward(color, LIGHT_BG, f64::from(step) * 0.05);
                if contrast_ratio(candidate, DARK_BG) >= 4.5 {
                    return candidate;
                }
            }
            color
        }
        Background::Light => {
            if contrast_ratio(color, LIGHT_BG) >= 4.5 {
                return color;
            }
            for step in 1..=20 {
                let candidate = blend_toward(color, DARK_BG, f64::from(step) * 0.05);
                if contrast_ratio(candidate, LIGHT_BG) >= 4.5 {
                    return candidate;
                }
            }
            color
        }
        Background::Unknown => {
            let min_contrast = 3.0;
            if contrast_ratio(color, DARK_BG) >= min_contrast
                && contrast_ratio(color, LIGHT_BG) >= min_contrast
            {
                return color;
            }
            let target = if contrast_ratio(color, LIGHT_BG) < min_contrast {
                DARK_BG
            } else {
                LIGHT_BG
            };
            let mut best = color;
            let mut best_min = contrast_ratio(color, DARK_BG).min(contrast_ratio(color, LIGHT_BG));
            for step in 1..=20 {
                let candidate = blend_toward(color, target, f64::from(step) * 0.05);
                let c_dark = contrast_ratio(candidate, DARK_BG);
                let c_light = contrast_ratio(candidate, LIGHT_BG);
                let pair_min = c_dark.min(c_light);
                if pair_min > best_min {
                    best = candidate;
                    best_min = pair_min;
                }
                if c_dark >= min_contrast && c_light >= min_contrast {
                    return candidate;
                }
            }
            best
        }
    }
}

/// Decode an xterm 256-color index (`16..=255`) back to its sRGB value.
pub fn ansi256_to_rgb(index: u8) -> Rgb {
    const CUBE_LEVELS: [u8; 6] = [0x00, 0x5F, 0x87, 0xAF, 0xD7, 0xFF];
    if index >= 232 {
        let gray = 8 + (index - 232) * 10;
        return Rgb::new(gray, gray, gray);
    }
    let idx = index.saturating_sub(16);
    let r = idx / 36;
    let g = (idx % 36) / 6;
    let b = idx % 6;
    Rgb::new(
        CUBE_LEVELS[(r as usize).min(5)],
        CUBE_LEVELS[(g as usize).min(5)],
        CUBE_LEVELS[(b as usize).min(5)],
    )
}

fn meets_contrast(color: Rgb, background: Background) -> bool {
    match background {
        Background::Dark => contrast_ratio(color, DARK_BG) >= 4.5,
        Background::Light => contrast_ratio(color, LIGHT_BG) >= 4.5,
        Background::Unknown => {
            contrast_ratio(color, DARK_BG) >= 3.0 && contrast_ratio(color, LIGHT_BG) >= 3.0
        }
    }
}

/// Map an sRGB color to the nearest xterm 256-color index (`16..=255`), avoiding the
/// theme-dependent indices `0..=15`.
pub fn rgb_to_ansi256(color: Rgb) -> u8 {
    rgb_to_ansi256_filtered(color, |_| true)
}

/// Map `color` to the nearest xterm 256-color index (`16..=255`) that still satisfies the
/// legibility contrast target for `background` after quantization.
pub fn rgb_to_legible_ansi256(color: Rgb, background: Background) -> u8 {
    rgb_to_ansi256_filtered(color, |candidate| meets_contrast(candidate, background))
}

fn rgb_to_ansi256_filtered(color: Rgb, accept: impl Fn(Rgb) -> bool) -> u8 {
    let distance_sq = |a: Rgb, b: Rgb| -> i32 {
        let dr = i32::from(a.r) - i32::from(b.r);
        let dg = i32::from(a.g) - i32::from(b.g);
        let db = i32::from(a.b) - i32::from(b.b);
        // Fixed 2/4/3 RGB weights emphasize green luminance sensitivity without floating-point
        // overhead.
        2 * dr * dr + 4 * dg * dg + 3 * db * db
    };

    let mut best_index = None;
    let mut best_dist = i32::MAX;
    let mut fallback_index = 16u8;
    let mut fallback_dist = i32::MAX;

    for index in 16..=255u8 {
        let candidate = ansi256_to_rgb(index);
        let dist = distance_sq(color, candidate);
        if dist < fallback_dist {
            fallback_dist = dist;
            fallback_index = index;
        }
        if accept(candidate) && dist < best_dist {
            best_dist = dist;
            best_index = Some(index);
        }
    }

    best_index.unwrap_or(fallback_index)
}

const ACCENT_COUNT: usize = MODEL_COLORS.len();
const MODE_COUNT: usize = 3;
const BACKGROUND_COUNT: usize = 3;
const BOLD_COUNT: usize = 2;
const SGR_TABLE_LEN: usize = ACCENT_COUNT * MODE_COUNT * BACKGROUND_COUNT * BOLD_COUNT;

fn mode_index(mode: ColorMode) -> usize {
    match mode {
        ColorMode::None => 0,
        ColorMode::Ansi256 => 1,
        ColorMode::TrueColor => 2,
    }
}

fn background_index(background: Background) -> usize {
    match background {
        Background::Dark => 0,
        Background::Light => 1,
        Background::Unknown => 2,
    }
}

fn sgr_index(accent: ModelAccent, mode: ColorMode, background: Background, bold: bool) -> usize {
    (((accent as usize * MODE_COUNT + mode_index(mode)) * BACKGROUND_COUNT
        + background_index(background))
        * BOLD_COUNT)
        + usize::from(bold)
}

fn sgr_foreground_direct(
    accent: ModelAccent,
    mode: ColorMode,
    background: Background,
    bold: bool,
) -> Option<String> {
    let rgb = legible_srgb(accent.srgb(), background);
    let prefix = if bold { "1;" } else { "" };
    match mode {
        ColorMode::None => None,
        ColorMode::TrueColor => Some(format!("{prefix}38;2;{};{};{}", rgb.r, rgb.g, rgb.b)),
        ColorMode::Ansi256 => Some(format!(
            "{prefix}38;5;{}",
            rgb_to_legible_ansi256(rgb, background)
        )),
    }
}

fn build_sgr_table() -> Vec<Option<String>> {
    let mut table = vec![None; SGR_TABLE_LEN];
    for spec in MODEL_COLORS {
        for mode in [ColorMode::None, ColorMode::Ansi256, ColorMode::TrueColor] {
            for background in [Background::Dark, Background::Light, Background::Unknown] {
                for bold in [false, true] {
                    table[sgr_index(spec.accent, mode, background, bold)] =
                        sgr_foreground_direct(spec.accent, mode, background, bold);
                }
            }
        }
    }
    table
}

fn sgr_table() -> &'static [Option<String>] {
    static TABLE: OnceLock<Vec<Option<String>>> = OnceLock::new();
    TABLE.get_or_init(build_sgr_table)
}

/// Format the SGR parameter sequence for `accent` under `mode` and `background` (without the
/// leading `\x1b[` or the trailing `m`). Returns `None` when color is disabled.
pub fn sgr_foreground(
    accent: ModelAccent,
    mode: ColorMode,
    background: Background,
    bold: bool,
) -> Option<String> {
    sgr_foreground_str(accent, mode, background, bold).map(str::to_owned)
}

/// Like [`sgr_foreground`], but borrows the cached parameter sequence without allocating.
pub fn sgr_foreground_str(
    accent: ModelAccent,
    mode: ColorMode,
    background: Background,
    bold: bool,
) -> Option<&'static str> {
    sgr_table()[sgr_index(accent, mode, background, bold)].as_deref()
}

/// Wrap `text` with ANSI escape codes for `accent`, or return `text` unchanged when color is
/// disabled.
pub fn paint_model_text(
    text: &str,
    accent: Option<ModelAccent>,
    mode: ColorMode,
    background: Background,
    bold: bool,
) -> String {
    let Some(accent) = accent else {
        return text.to_string();
    };
    let Some(sgr) = sgr_foreground_str(accent, mode, background, bold) else {
        return text.to_string();
    };
    format!("\x1b[{sgr}m{text}\x1b[0m")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authoritative_table_contains_all_21_models_with_exact_values() {
        assert_eq!(MODEL_COLORS.len(), 21);
        assert_eq!(ModelAccent::Gpt63Astra.spec().srgb_hex, "#6461D0");
        assert_eq!(ModelAccent::Gpt63Astra.display_p3().unwrap().hex, "#6361C9");
        assert_eq!(ModelAccent::Gpt62Sol.srgb(), Rgb::new(0xFB, 0xAF, 0x00));
        assert_eq!(ModelAccent::Gpt6Luna.srgb(), Rgb::new(0xB6, 0xCD, 0xE3));
        assert_eq!(ModelAccent::DeepSeek.srgb(), Rgb::new(0x4D, 0x6B, 0xFE));
        assert_eq!(ModelAccent::GptAda.srgb(), Rgb::new(0x38, 0x9C, 0x78));
        assert_eq!(ModelAccent::GptAda.display_p3(), None);
        assert_eq!(
            ModelAccent::AnthropicClaude.srgb(),
            Rgb::new(0xD9, 0x77, 0x57)
        );
        assert_eq!(
            ModelAccent::Gemini4Helium.srgb(),
            Rgb::new(0xF2, 0x8D, 0xA8)
        );
        assert_eq!(ModelAccent::Gemini4Neon.srgb(), Rgb::new(0xF0, 0x44, 0x44));
        assert_eq!(
            ModelAccent::Gemini4Carbon.srgb(),
            Rgb::new(0x68, 0x74, 0x7D)
        );
        assert_eq!(
            ModelAccent::Gemini4Hydrogen.srgb(),
            Rgb::new(0xBA, 0x47, 0x7E)
        );
        assert_eq!(ModelAccent::Gemini4Argon.srgb(), Rgb::new(0x93, 0x75, 0xD4));
        assert_eq!(ModelAccent::Mistral5Nano.srgb(), Rgb::new(0x76, 0xB9, 0x00));
        assert_eq!(
            ModelAccent::Mistral5Flash.srgb(),
            Rgb::new(0xFF, 0x82, 0x04)
        );
        assert_eq!(ModelAccent::Inkling.srgb(), Rgb::new(0x58, 0x6F, 0x86));
        assert_eq!(ModelAccent::InklingSmall.srgb(), Rgb::new(0x8B, 0xA6, 0xB8));
        assert_eq!(
            ModelAccent::Inkling2Small.srgb(),
            Rgb::new(0x20, 0xA2, 0xA6)
        );
        assert_eq!(ModelAccent::Afm3Core.srgb(), Rgb::new(0xA1, 0xA1, 0xA6));
        assert_eq!(
            ModelAccent::Afm3CoreAdvanced.srgb(),
            Rgb::new(0xB6, 0xA4, 0x8D)
        );
        assert_eq!(ModelAccent::Afm3Cloud.srgb(), Rgb::new(0x56, 0xB4, 0xD3));
        assert_eq!(ModelAccent::Afm3CloudPro.srgb(), Rgb::new(0xA6, 0x6C, 0xDD));
        assert_eq!(ModelAccent::Adm3Cloud.srgb(), Rgb::new(0xE8, 0x8A, 0x6D));
    }

    #[test]
    fn resolves_aliases_provider_prefixes_and_route_labels() {
        let cases = [
            ("gpt-6.3-astra", Some(ModelAccent::Gpt63Astra)),
            ("openai/gpt-6.3-astra:high", Some(ModelAccent::Gpt63Astra)),
            (
                "astra · on your ChatGPT subscription",
                Some(ModelAccent::Gpt63Astra),
            ),
            ("sol", Some(ModelAccent::Gpt62Sol)),
            ("gpt-6-luna", Some(ModelAccent::Gpt6Luna)),
            ("gpt-ada", Some(ModelAccent::GptAda)),
            (
                "deepseek/deepseek-v4.1-flash-1214@deepinfra/fp8:high",
                Some(ModelAccent::DeepSeek),
            ),
            ("deepseek-v4.1-flash, metered", Some(ModelAccent::DeepSeek)),
            (
                "anthropic/claude-opus-4-6",
                Some(ModelAccent::AnthropicClaude),
            ),
            ("opus", Some(ModelAccent::AnthropicClaude)),
            ("sonnet", Some(ModelAccent::AnthropicClaude)),
            ("haiku", Some(ModelAccent::AnthropicClaude)),
            ("google/gemini-4-helium", Some(ModelAccent::Gemini4Helium)),
            ("~google/gemini-neon-latest", Some(ModelAccent::Gemini4Neon)),
            ("gemini-4-carbon", Some(ModelAccent::Gemini4Carbon)),
            (
                "google/gemini-4-hydrogen",
                Some(ModelAccent::Gemini4Hydrogen),
            ),
            ("argon", Some(ModelAccent::Gemini4Argon)),
            ("mistralai/mistral-5-nano", Some(ModelAccent::Mistral5Nano)),
            (
                "mistral/mistral-5-flash:medium",
                Some(ModelAccent::Mistral5Flash),
            ),
            ("inkling", Some(ModelAccent::Inkling)),
            ("inkling-small", Some(ModelAccent::InklingSmall)),
            ("inkling-2-small", Some(ModelAccent::Inkling2Small)),
            ("afm-3-core", Some(ModelAccent::Afm3Core)),
            ("afm-3-core-advanced", Some(ModelAccent::Afm3CoreAdvanced)),
            ("afm-3-cloud", Some(ModelAccent::Afm3Cloud)),
            ("afm-3-cloud-pro", Some(ModelAccent::Afm3CloudPro)),
            ("adm-3-cloud", Some(ModelAccent::Adm3Cloud)),
            ("unknown-local-model", None),
            ("solaris-7b", None),
            ("carbonara", None),
            ("acme/sol-7b", None),
            ("Helsinki-NLP/opus-mt-en-de", None),
        ];
        for (input, expected) in cases {
            assert_eq!(resolve_model_accent(input), expected, "input={input:?}");
        }
    }

    #[test]
    fn every_model_color_is_legible_on_dark_light_and_unknown_backgrounds() {
        for spec in MODEL_COLORS {
            for (bg, min_dark, min_light) in [
                (Background::Dark, 4.5, 0.0),
                (Background::Light, 0.0, 4.5),
                (Background::Unknown, 3.0, 3.0),
            ] {
                let rgb = legible_srgb(spec.srgb, bg);
                assert!(
                    contrast_ratio(rgb, DARK_BG) >= min_dark
                        && contrast_ratio(rgb, LIGHT_BG) >= min_light,
                    "{} truecolor ({bg:?}): dark={:.2} light={:.2}",
                    spec.display_name,
                    contrast_ratio(rgb, DARK_BG),
                    contrast_ratio(rgb, LIGHT_BG)
                );
                let ansi = rgb_to_legible_ansi256(rgb, bg);
                assert!(
                    ansi >= 16,
                    "{}: ansi index {ansi} must not use 0..15",
                    spec.display_name
                );
                let quantized = ansi256_to_rgb(ansi);
                assert!(
                    contrast_ratio(quantized, DARK_BG) >= min_dark
                        && contrast_ratio(quantized, LIGHT_BG) >= min_light,
                    "{} 256-color idx {ansi} ({bg:?}): dark={:.2} light={:.2}",
                    spec.display_name,
                    contrast_ratio(quantized, DARK_BG),
                    contrast_ratio(quantized, LIGHT_BG)
                );
            }
        }
    }

    #[test]
    fn no_color_mode_emits_no_escape_sequences() {
        assert_eq!(
            sgr_foreground(
                ModelAccent::Gemini4Neon,
                ColorMode::None,
                Background::Dark,
                false
            ),
            None
        );
        assert_eq!(
            paint_model_text(
                "neon",
                Some(ModelAccent::Gemini4Neon),
                ColorMode::None,
                Background::Dark,
                false
            ),
            "neon"
        );
        assert!(sgr_foreground(
            ModelAccent::AnthropicClaude,
            ColorMode::TrueColor,
            Background::Dark,
            false
        )
        .unwrap()
        .starts_with("38;2;"));
        assert!(sgr_foreground(
            ModelAccent::AnthropicClaude,
            ColorMode::Ansi256,
            Background::Dark,
            true
        )
        .unwrap()
        .starts_with("1;38;5;"));
    }

    #[test]
    fn cached_sgr_matches_direct_computation_for_every_parameter_combination() {
        // DESIGN.md CMD-11
        for spec in MODEL_COLORS {
            for mode in [ColorMode::None, ColorMode::Ansi256, ColorMode::TrueColor] {
                for background in [Background::Dark, Background::Light, Background::Unknown] {
                    for bold in [false, true] {
                        let direct = sgr_foreground_direct(spec.accent, mode, background, bold);
                        assert_eq!(
                            sgr_foreground(spec.accent, mode, background, bold),
                            direct,
                            "owned cache mismatch for {} {mode:?} {background:?} bold={bold}",
                            spec.display_name
                        );
                        assert_eq!(
                            sgr_foreground_str(spec.accent, mode, background, bold),
                            direct.as_deref(),
                            "borrowed cache mismatch for {} {mode:?} {background:?} bold={bold}",
                            spec.display_name
                        );
                    }
                }
            }
        }
    }
}
