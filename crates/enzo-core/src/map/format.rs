//! Map text format: metadata, legend, and grid.
//!
//! New format:
//! ```text
//! name: Level 1
//! world: grasslands
//! background: hills
//! stage: 1
//!
//! [legend]
//! . = block:empty
//! # = block:ground
//! E = enemy:slime
//! P = marker:player
//! F = marker:flag
//!
//! [map]
//! <ASCII grid>
//! ```
//!
//! Legacy format (plain grid, no section headers/metadata block) is still accepted.

use std::collections::{BTreeMap, HashMap};

use super::block::BlockId;
use super::blocks;

/// Background configuration metadata for a stage/level.
/// Decoupled from the stage number so stages can reference any background.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct BackgroundMetadata {
    /// Background kind/id (e.g. "hills_day"). Empty means default.
    pub kind: String,
}

impl BackgroundMetadata {
    pub fn new(kind: impl Into<String>) -> Self {
        Self { kind: kind.into() }
    }

    pub fn is_empty(&self) -> bool {
        self.kind.trim().is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapMetadata {
    pub name: String,
    pub world: String,
    pub background: BackgroundMetadata,
    /// Background music id (sound-forge/music id).
    pub music: String,
    pub stage: u32,
    /// XP granted to players when this level is cleared.
    pub clear_xp: u32,
}

impl Default for MapMetadata {
    fn default() -> Self {
        Self {
            name: String::new(),
            world: String::new(),
            background: BackgroundMetadata::default(),
            music: String::new(),
            stage: 1,
            clear_xp: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnemySpawnDef {
    pub tile: (usize, usize),
    pub kind: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemSpawnDef {
    pub tile: (usize, usize),
    /// Item kind id (see `ItemKind::from_id` / `ItemKind::id`).
    pub kind: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignTextDef {
    pub tile: (usize, usize),
    /// Localized texts by language code ("en", "pt", ...).
    pub texts: BTreeMap<String, String>,
}

impl SignTextDef {
    pub fn text_for_lang(&self, lang: &str) -> Option<&str> {
        let lang = lang.trim().to_ascii_lowercase();
        if let Some(v) = self.texts.get(&lang) {
            return Some(v.as_str());
        }
        // common aliases
        let alias = match lang.as_str() {
            "pt-br" | "pt_br" | "ptbr" => "pt",
            "en-us" | "en_us" => "en",
            _ => lang.as_str(),
        };
        if let Some(v) = self.texts.get(alias) {
            return Some(v.as_str());
        }
        self.texts
            .get("en")
            .map(|s| s.as_str())
            .or_else(|| self.texts.values().next().map(|s| s.as_str()))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LegendTarget {
    Block(BlockId),
    PlayerSpawn,
    Enemy(String),
    Item(String),
    Flag,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Legend {
    map: HashMap<char, LegendTarget>,
}

impl Legend {
    pub fn insert(&mut self, symbol: char, target: LegendTarget) {
        self.map.insert(symbol, target);
    }

    pub fn get(&self, symbol: char) -> Option<&LegendTarget> {
        self.map.get(&symbol)
    }

    /// Default legend matching the historical symbol set.
    pub fn defaults() -> Self {
        let mut l = Self::default();
        for def in blocks::BLOCK_DEFS {
            if let Some(sym) = def.symbol {
                l.insert(sym, LegendTarget::Block(def.id));
            }
        }
        // Ensure common empties exist.
        l.insert('.', LegendTarget::Block(BlockId::Empty));
        l.insert('P', LegendTarget::PlayerSpawn);
        l.insert('E', LegendTarget::Enemy("slime".to_owned()));
        l.insert('F', LegendTarget::Flag);
        l
    }

    pub fn parse_value(symbol: char, value: &str) -> Option<LegendTarget> {
        let value = value.trim();
        let (kind, id) = value
            .split_once(':')
            .map(|(k, v)| (k.trim(), v.trim()))
            .unwrap_or(("", value));
        match kind {
            "block" => blocks::block_def_by_id(id).map(|d| LegendTarget::Block(d.id)),
            "enemy" => Some(LegendTarget::Enemy(if id.is_empty() {
                "slime".to_owned()
            } else {
                id.to_owned()
            })),
            "item" | "pickup" => Some(LegendTarget::Item(if id.is_empty() {
                "enzotella_small".to_owned()
            } else {
                id.to_owned()
            })),
            "marker" | "spawn" => match id {
                "player" | "player_spawn" | "P" => Some(LegendTarget::PlayerSpawn),
                "flag" | "goal" | "F" => Some(LegendTarget::Flag),
                _ => None,
            },
            "" => {
                // Shorthand: block id or legacy marker
                if let Some(d) = blocks::block_def_by_id(value) {
                    Some(LegendTarget::Block(d.id))
                } else {
                    match value {
                        "player" | "P" => Some(LegendTarget::PlayerSpawn),
                        "flag" | "F" => Some(LegendTarget::Flag),
                        _ => Some(LegendTarget::Enemy(value.to_owned())),
                    }
                }
            }
            _ => {
                let _ = symbol;
                None
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedMapText {
    pub metadata: MapMetadata,
    pub legend: Legend,
    pub grid: String,
    pub signs: Vec<SignTextDef>,
    /// Sign translations declared on legend definitions (symbol -> lang -> text).
    /// Applied to placed sign tiles when no coordinate sign exists for that tile.
    pub legend_sign_texts: BTreeMap<char, BTreeMap<String, String>>,
    pub used_new_format: bool,
}

fn parse_u32_meta(input: &str, key: &str) -> Option<u32> {
    for part in input.split(|c: char| c.is_whitespace() || c == '|' || c == ',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if let Some((k, v)) = part.split_once('=') {
            if k.trim().eq_ignore_ascii_case(key) {
                let v = v.trim().trim_matches('"').trim_matches('\'');
                if let Ok(n) = v.parse::<u32>() {
                    return Some(n);
                }
            }
        }
    }
    None
}

fn parse_lang_text_pairs(input: &str) -> BTreeMap<String, String> {
    // Supports: en=Hello | pt=Ola
    // and: en="Hello world" pt="Ola mundo"
    let mut texts = BTreeMap::new();
    let mut s = input.trim();

    // Pipe-delimited legacy form.
    if s.contains('|') {
        for part in s.split('|') {
            let part = part.trim();
            if let Some((lang, text)) = part.split_once('=') {
                let lang = lang.trim().to_ascii_lowercase();
                let text = unquote(text.trim()).trim().to_owned();
                if !lang.is_empty() && !text.is_empty() {
                    texts.insert(lang, text);
                }
            }
        }
        return texts;
    }

    // Quoted/keyed form: key="..." key2="..."
    while !s.is_empty() {
        let Some(eq) = s.find('=') else {
            break;
        };
        let lang = s[..eq].trim().to_ascii_lowercase();
        let rest = s[eq + 1..].trim_start();
        if lang.is_empty() {
            break;
        }
        let (value, next) = if let Some(stripped) = rest.strip_prefix('"') {
            let mut out = String::new();
            let mut escaped = false;
            let mut end = stripped.len();
            for (i, ch) in stripped.char_indices() {
                if escaped {
                    out.push(ch);
                    escaped = false;
                    continue;
                }
                if ch == '\\' {
                    escaped = true;
                    continue;
                }
                if ch == '"' {
                    end = i + ch.len_utf8();
                    break;
                }
                out.push(ch);
            }
            let after = stripped[end..].trim_start();
            (out, after)
        } else {
            // Unquoted single token/value until next whitespace+key= pattern.
            // Fallback: take the rest.
            let mut cut = rest.len();
            // try to detect next " lang="
            let bytes = rest.as_bytes();
            let mut i = 0;
            while i < bytes.len() {
                if bytes[i] == b' ' {
                    let tail = rest[i..].trim_start();
                    if let Some(eq2) = tail.find('=') {
                        let maybe_key = tail[..eq2].trim();
                        if !maybe_key.is_empty()
                            && maybe_key
                                .chars()
                                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
                        {
                            cut = i;
                            break;
                        }
                    }
                }
                i += 1;
            }
            (rest[..cut].trim().to_owned(), rest[cut..].trim_start())
        };
        let value = value.trim().to_owned();
        if !value.is_empty() {
            texts.insert(lang, value);
        }
        if next == s {
            break;
        }
        s = next;
    }
    texts
}

fn unquote(s: &str) -> &str {
    let s = s.trim();
    if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
        return &s[1..s.len() - 1];
    }
    s
}

fn parse_sign_line(line: &str) -> Option<SignTextDef> {
    // Format: col,row: en=Hello | pt=Ola
    let (coord, rest) = line.split_once(':')?;
    let (x_s, y_s) = coord.trim().split_once(',')?;
    let col = x_s.trim().parse::<usize>().ok()?;
    let row = y_s.trim().parse::<usize>().ok()?;
    let texts = parse_lang_text_pairs(rest);
    if texts.is_empty() {
        return None;
    }
    Some(SignTextDef {
        tile: (col, row),
        texts,
    })
}

pub fn parse_map_text(source: &str) -> ParsedMapText {
    let source = source.replace("\r\n", "\n");
    let trimmed = source.trim_matches('\n');
    if trimmed.is_empty() {
        return ParsedMapText {
            metadata: MapMetadata::default(),
            legend: Legend::defaults(),
            grid: String::new(),
            signs: Vec::new(),
            legend_sign_texts: BTreeMap::new(),
            used_new_format: false,
        };
    }

    let has_sections = trimmed.lines().any(|l| {
        let t = l.trim();
        t.eq_ignore_ascii_case("[map]")
            || t.eq_ignore_ascii_case("[legend]")
            || t.eq_ignore_ascii_case("[metadata]")
            || t.eq_ignore_ascii_case("[signs]")
    });
    let has_header = looks_like_metadata_header(trimmed);

    if !has_sections && !has_header {
        return ParsedMapText {
            metadata: MapMetadata::default(),
            legend: Legend::defaults(),
            grid: trimmed.to_owned(),
            signs: Vec::new(),
            legend_sign_texts: BTreeMap::new(),
            used_new_format: false,
        };
    }

    let mut metadata = MapMetadata::default();
    let mut legend = Legend::defaults();
    let mut section = "metadata";
    let mut grid_lines: Vec<&str> = Vec::new();
    let mut signs: Vec<SignTextDef> = Vec::new();
    let mut legend_sign_texts: BTreeMap<char, BTreeMap<String, String>> = BTreeMap::new();
    let mut saw_structured = false;

    for line in trimmed.lines() {
        let t = line.trim();
        if t.is_empty() {
            if section == "map" {
                // preserve intentional? map rows shouldn't be empty in legacy maps, ignore
            }
            continue;
        }
        if t.starts_with('#') && section != "map" {
            continue;
        }
        let lower = t.to_ascii_lowercase();
        if lower == "[metadata]" {
            section = "metadata";
            saw_structured = true;
            continue;
        }
        if lower == "[legend]" {
            section = "legend";
            saw_structured = true;
            continue;
        }
        if lower == "[map]" || lower == "[grid]" {
            section = "map";
            saw_structured = true;
            continue;
        }
        if lower == "[signs]" {
            section = "signs";
            saw_structured = true;
            continue;
        }
        if lower == "---" {
            // convenience separator: advance metadata->legend->map
            section = match section {
                "metadata" => "legend",
                "legend" => "map",
                _ => "map",
            };
            saw_structured = true;
            continue;
        }

        match section {
            "metadata" => {
                if let Some((k, v)) = t.split_once(':') {
                    let k = k.trim().to_ascii_lowercase();
                    let v = v.trim().to_owned();
                    saw_structured = true;
                    match k.as_str() {
                        "name" | "title" => metadata.name = v,
                        "world" => metadata.world = v,
                        "background" | "bg" => metadata.background = BackgroundMetadata::new(v),
                        "music" | "bgm" | "song" => metadata.music = v,
                        "stage" | "level" => metadata.stage = v.parse().unwrap_or(1),
                        "clear_xp" | "clearxp" | "completion_xp" => {
                            metadata.clear_xp = v.parse().unwrap_or(0)
                        }
                        _ => {}
                    }
                } else if !saw_structured && looks_like_grid_line(t) {
                    grid_lines.push(line);
                    section = "map";
                }
            }
            "legend" => {
                if let Some((sym_s, val)) = t.split_once('=') {
                    let sym_s = sym_s.trim();
                    let symbol = sym_s.chars().next().unwrap_or('.');
                    // Support definition metadata:
                    // ? = block:sign en="Jump..." pt="Pule..."
                    // ? = block:sign | en=Jump... | pt=Pule...
                    let (target_part, meta_part) = if let Some((left, right)) = val.split_once('|')
                    {
                        (left.trim(), right.trim().to_owned())
                    } else {
                        // split target token from trailing metadata (en=..., pt=..., clear_xp=..., etc.)
                        let v = val.trim();
                        let mut split_idx: Option<usize> = None;
                        for (idx, _) in v.match_indices('=') {
                            // find start of key token before '='
                            let key_start = v[..idx]
                                .rfind(|c: char| c.is_whitespace())
                                .map(|i| i + 1)
                                .unwrap_or(0);
                            let key = &v[key_start..idx];
                            if !key.is_empty()
                                && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                                && key_start > 0
                            {
                                // only treat as metadata if key is a known/metadata-like token
                                let k = key.to_ascii_lowercase();
                                if matches!(
                                    k.as_str(),
                                    "en" | "pt" | "clear_xp" | "clearxp" | "completion_xp"
                                ) {
                                    split_idx = Some(key_start - 1);
                                    break;
                                }
                            }
                        }
                        if let Some(idx) = split_idx {
                            (&v[..idx], v[idx..].trim().to_owned())
                        } else {
                            (v, String::new())
                        }
                    };
                    if let Some(target) = Legend::parse_value(symbol, target_part) {
                        let meta_src = if val.contains('|') {
                            val.split_once('|').map(|(_, r)| r).unwrap_or("")
                        } else {
                            &meta_part
                        };
                        let texts = if meta_src.trim().is_empty() {
                            BTreeMap::new()
                        } else {
                            parse_lang_text_pairs(meta_src)
                        };
                        if !texts.is_empty() {
                            legend_sign_texts.insert(symbol, texts);
                        }
                        if matches!(target, LegendTarget::Flag) {
                            if let Some(xp) = parse_u32_meta(meta_src, "clear_xp") {
                                metadata.clear_xp = xp;
                            }
                        }
                        legend.insert(symbol, target);
                    }
                } else if looks_like_grid_line(t) {
                    // legend ended implicitly
                    grid_lines.push(line);
                    section = "map";
                }
            }
            "signs" => {
                if let Some(def) = parse_sign_line(t) {
                    signs.push(def);
                }
            }
            "map" => {
                // keep original line content (but not trailing \r)
                grid_lines.push(line.trim_end_matches('\r'));
            }
            _ => {}
        }
    }

    if !saw_structured {
        return ParsedMapText {
            metadata: MapMetadata::default(),
            legend: Legend::defaults(),
            grid: trimmed.to_owned(),
            signs: Vec::new(),
            legend_sign_texts: BTreeMap::new(),
            used_new_format: false,
        };
    }

    ParsedMapText {
        metadata,
        legend,
        grid: grid_lines.join("\n"),
        signs,
        legend_sign_texts,
        used_new_format: true,
    }
}

fn looks_like_metadata_header(source: &str) -> bool {
    let mut lines = source
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.trim().starts_with('#'));
    let Some(first) = lines.next() else {
        return false;
    };
    let t = first.trim();
    if let Some((k, _)) = t.split_once(':') {
        matches!(
            k.trim().to_ascii_lowercase().as_str(),
            "name" | "title" | "world" | "background" | "bg" | "stage" | "level"
        )
    } else {
        false
    }
}

fn looks_like_grid_line(line: &str) -> bool {
    let t = line.trim();
    !t.is_empty() && !t.contains(':') && !t.starts_with('[')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legend_sign_definition_parses_translations() {
        let src = r#"
name: T
world: w
background: hills_day
music: stage_theme
stage: 1

[legend]
. = block:empty
# = block:ground
P = marker:player
F = marker:flag
? = block:sign en="Hello" pt="Ola"

[map]
P?F
###
"#;
        let parsed = parse_map_text(src);
        let texts = parsed.legend_sign_texts.get(&'?').expect("sign def texts");
        assert_eq!(texts.get("en").map(String::as_str), Some("Hello"));
        assert_eq!(texts.get("pt").map(String::as_str), Some("Ola"));
    }
}
