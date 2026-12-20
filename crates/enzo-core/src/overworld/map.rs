//! Overworld text map format, parser, and runtime map.

use std::collections::BTreeMap;
use std::fmt;

use super::tile::{def_by_name, OverworldTileDef, OverworldTileId};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverworldStageDef {
    pub tile: (usize, usize),
    /// Stable id (defaults to level filename stem).
    pub id: String,
    /// Level asset/path reference (metadata-driven assignment).
    pub level: String,
    pub name: String,
    pub description: String,
    /// Legacy/manual unlock requirements (still supported).
    pub unlock_requires: Vec<String>,
}

fn id_matches(cleared: &std::collections::BTreeSet<String>, id: &str) -> bool {
    if cleared.contains(id) {
        return true;
    }
    // Backward compat: 1xN <-> levelN
    if let Some(n) = id.strip_prefix("1x") {
        let legacy = format!("level{n}");
        if cleared.contains(&legacy) {
            return true;
        }
    }
    if let Some(n) = id.strip_prefix("level") {
        let modern = format!("1x{n}");
        if cleared.contains(&modern) {
            return true;
        }
    }
    false
}

impl OverworldStageDef {
    pub fn is_cleared(&self, cleared: &std::collections::BTreeSet<String>) -> bool {
        id_matches(cleared, &self.id)
    }

    pub fn is_unlocked_by(&self, cleared: &std::collections::BTreeSet<String>) -> bool {
        self.unlock_requires.iter().all(|r| id_matches(cleared, r))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverworldPathGroup {
    pub id: String,
    pub locked: bool,
    /// Unlock this group when any/all referenced levels are cleared.
    /// Format in text: unlock_on_cleared=level1,level2
    pub unlock_on_cleared: Vec<String>,
}

impl OverworldPathGroup {
    pub fn is_locked(&self, cleared: &std::collections::BTreeSet<String>) -> bool {
        if !self.locked {
            return false;
        }
        if self.unlock_on_cleared.is_empty() {
            return true;
        }
        // Event: unlock when all referenced levels are cleared.
        !self
            .unlock_on_cleared
            .iter()
            .all(|id| id_matches(cleared, id))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct OverworldMetadata {
    pub name: String,
    pub world: String,
    pub background: String,
    pub music: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverworldMap {
    width: usize,
    height: usize,
    base_tiles: Vec<OverworldTileId>,
    overlay_tiles: Vec<OverworldTileId>,
    top_tiles: Vec<OverworldTileId>,
    /// Per-tile path group id (for path/street tiles).
    path_groups_by_tile: Vec<Option<String>>,
    /// Optional per-tile walkable override from legend.
    walkable_overrides: Vec<Option<bool>>,
    /// Tiles marked as spawn points (walkable start positions).
    spawn_points: Vec<(usize, usize)>,
    pub metadata: OverworldMetadata,
    pub stages: Vec<OverworldStageDef>,
    pub path_groups: Vec<OverworldPathGroup>,
    pub start: (usize, usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OverworldError {
    Empty,
    InconsistentWidth {
        row: usize,
        expected: usize,
        found: usize,
    },
    UnknownSymbol {
        row: usize,
        col: usize,
        symbol: char,
    },
    UnknownLegendValue(String),
    MissingStart,
    InvalidStageLine(String),
    DuplicateStageId(String),
}

impl fmt::Display for OverworldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "empty overworld map"),
            Self::InconsistentWidth {
                row,
                expected,
                found,
            } => write!(f, "row {row} has {found} columns; expected {expected}"),
            Self::UnknownSymbol { row, col, symbol } => {
                write!(f, "unknown symbol '{symbol}' at ({row}, {col})")
            }
            Self::UnknownLegendValue(v) => write!(f, "unknown legend value '{v}'"),
            Self::MissingStart => write!(f, "overworld has no start/stage"),
            Self::InvalidStageLine(s) => write!(f, "invalid stage line: {s}"),
            Self::DuplicateStageId(id) => write!(f, "duplicate stage id '{id}'"),
        }
    }
}

impl std::error::Error for OverworldError {}

impl OverworldMap {
    pub fn parse(source: &str) -> Result<Self, OverworldError> {
        let source = source.replace("\r\n", "\n");
        let trimmed = source.trim_matches('\n');
        if trimmed.trim().is_empty() {
            return Err(OverworldError::Empty);
        }

        let mut metadata = OverworldMetadata::default();
        let mut legend: BTreeMap<char, OverworldTileId> = BTreeMap::new();
        let mut legend_group: BTreeMap<char, String> = BTreeMap::new();
        let mut legend_stage: BTreeMap<char, LegendStageMeta> = BTreeMap::new();
        let mut legend_spawn: BTreeMap<char, bool> = BTreeMap::new();
        let mut legend_base: BTreeMap<char, OverworldTileId> = BTreeMap::new();
        let mut legend_overlay: BTreeMap<char, OverworldTileId> = BTreeMap::new();
        let mut legend_top: BTreeMap<char, OverworldTileId> = BTreeMap::new();
        let mut legend_walkable: BTreeMap<char, bool> = BTreeMap::new();
        for def in super::tile::TILE_DEFS {
            if let Some(sym) = def.symbol {
                legend.insert(sym, def.id);
            }
        }
        let mut stages: Vec<OverworldStageDef> = Vec::new();
        let mut path_groups: Vec<OverworldPathGroup> = Vec::new();
        let mut path_tiles: BTreeMap<(usize, usize), String> = BTreeMap::new();
        let mut grid_lines: Vec<String> = Vec::new();
        let mut section = "metadata";
        let mut start: Option<(usize, usize)> = None;

        for raw in trimmed.lines() {
            let t = raw.trim();
            if t.is_empty() || t.starts_with('#') {
                continue;
            }
            let lower = t.to_ascii_lowercase();
            match lower.as_str() {
                "[metadata]" => {
                    section = "metadata";
                    continue;
                }
                "[legend]" => {
                    section = "legend";
                    continue;
                }
                "[stages]" => {
                    section = "stages";
                    continue;
                }
                "[path_groups]" | "[paths_groups]" => {
                    section = "path_groups";
                    continue;
                }
                "[paths]" | "[path_tiles]" => {
                    section = "paths";
                    continue;
                }
                "[map]" | "[grid]" => {
                    section = "map";
                    continue;
                }
                "[base]" => {
                    section = "base";
                    continue;
                }
                "[overlay]" => {
                    section = "overlay";
                    continue;
                }
                _ => {}
            }

            match section {
                "metadata" => {
                    if let Some((k, v)) = t.split_once(':') {
                        match k.trim().to_ascii_lowercase().as_str() {
                            "name" | "title" => metadata.name = v.trim().to_owned(),
                            "world" => metadata.world = v.trim().to_owned(),
                            "background" => metadata.background = v.trim().to_owned(),
                            "music" | "bgm" | "song" => metadata.music = v.trim().to_owned(),
                            "start" => start = parse_coord(v.trim()),
                            _ => {}
                        }
                    }
                }
                "legend" => {
                    if let Some((sym_s, val)) = t.split_once('=') {
                        let sym = sym_s.trim().chars().next().unwrap_or('.');
                        let meta = parse_legend_value(val.trim())?;
                        legend.insert(sym, meta.tile);
                        if let Some(group) = meta.group {
                            legend_group.insert(sym, group);
                        }
                        if let Some(stage_meta) = meta.stage {
                            legend_stage.insert(sym, stage_meta);
                        }
                        if meta.spawn {
                            legend_spawn.insert(sym, true);
                        }
                        if let Some(b) = meta.base {
                            legend_base.insert(sym, b);
                        }
                        if let Some(o) = meta.overlay {
                            legend_overlay.insert(sym, o);
                        }
                        if let Some(t) = meta.top {
                            legend_top.insert(sym, t);
                        }
                        if let Some(w) = meta.walkable {
                            legend_walkable.insert(sym, w);
                        }
                    }
                }
                "stages" => {
                    stages.push(parse_stage_line(t)?);
                }
                "path_groups" => {
                    path_groups.push(parse_path_group_line(t)?);
                }
                "paths" => {
                    let (coord, group) = parse_path_tile_line(t)?;
                    path_tiles.insert(coord, group);
                }
                "map" => grid_lines.push(raw.trim_end_matches('\r').to_owned()),
                _ => {}
            }
        }

        if grid_lines.is_empty() {
            return Err(OverworldError::Empty);
        }
        let width = grid_lines[0].chars().count();
        let height = grid_lines.len();
        let mut base_tiles = vec![OverworldTileId::Empty; width * height];
        let mut overlay_tiles = vec![OverworldTileId::Empty; width * height];
        let mut top_tiles = vec![OverworldTileId::Empty; width * height];
        let mut legend_group_by_tile: Vec<Option<String>> = vec![None; width * height];
        let mut walkable_overrides: Vec<Option<bool>> = vec![None; width * height];
        let mut stage_from_legend: Vec<OverworldStageDef> = Vec::new();
        let mut spawn_points: Vec<(usize, usize)> = Vec::new();

        let is_overlay_tile = |id: OverworldTileId| {
            matches!(
                id,
                OverworldTileId::Path
                    | OverworldTileId::Stage
                    | OverworldTileId::Tree
                    | OverworldTileId::House
                    | OverworldTileId::Rock
                    | OverworldTileId::Palm
                    | OverworldTileId::Mountain
                    | OverworldTileId::Stone
            )
        };
        let is_base_tile = |id: OverworldTileId| {
            matches!(
                id,
                OverworldTileId::Grass
                    | OverworldTileId::Dirt
                    | OverworldTileId::Water
                    | OverworldTileId::Sand
                    | OverworldTileId::Street
            )
        };

        for (row, line) in grid_lines.iter().enumerate() {
            let found = line.chars().count();
            if found != width {
                return Err(OverworldError::InconsistentWidth {
                    row,
                    expected: width,
                    found,
                });
            }
            for (col, symbol) in line.chars().enumerate() {
                let Some(id) = legend.get(&symbol).copied() else {
                    return Err(OverworldError::UnknownSymbol { row, col, symbol });
                };
                let explicit_base = legend_base.get(&symbol).copied();
                let explicit_overlay = legend_overlay.get(&symbol).copied();
                let explicit_top = legend_top.get(&symbol).copied();
                if explicit_base.is_some() || explicit_overlay.is_some() || explicit_top.is_some() {
                    base_tiles[row * width + col] = explicit_base.unwrap_or(OverworldTileId::Grass);
                    overlay_tiles[row * width + col] =
                        explicit_overlay.unwrap_or(OverworldTileId::Empty);
                    top_tiles[row * width + col] = explicit_top.unwrap_or(OverworldTileId::Empty);
                } else if is_overlay_tile(id) {
                    overlay_tiles[row * width + col] = id;
                    base_tiles[row * width + col] = OverworldTileId::Grass;
                } else if is_base_tile(id) {
                    base_tiles[row * width + col] = id;
                } else {
                    // empty
                }
                if explicit_top.is_none() {
                    // no-op
                }

                if let Some(group) = legend_group.get(&symbol) {
                    legend_group_by_tile[row * width + col] = Some(group.clone());
                }
                if let Some(w) = legend_walkable.get(&symbol).copied() {
                    walkable_overrides[row * width + col] = Some(w);
                }
                if id == OverworldTileId::Stage
                    && !stage_from_legend.iter().any(|s| s.tile == (col, row))
                {
                    if let Some(meta) = legend_stage.get(&symbol) {
                        stage_from_legend.push(OverworldStageDef {
                            tile: (col, row),
                            id: meta.id.clone(),
                            level: meta.level.clone(),
                            name: meta.name.clone(),
                            description: meta.description.clone(),
                            unlock_requires: Vec::new(),
                        });
                    }
                }
                if legend_spawn.get(&symbol).copied().unwrap_or(false)
                    && !spawn_points.contains(&(col, row))
                {
                    spawn_points.push((col, row));
                    // spawn house should be overlay on grass; already handled
                }
            }
        }

        // Merge legend-declared stages (only when tile has no explicit [stages] entry).
        for sdef in stage_from_legend {
            if !stages.iter().any(|s| s.tile == sdef.tile) {
                stages.push(sdef);
            }
        }

        // normalize stages
        let mut seen = std::collections::BTreeSet::new();
        for stage in &mut stages {
            if stage.id.is_empty() {
                stage.id = filename_stem(&stage.level);
            }
            if stage.name.is_empty() {
                stage.name = stage.id.clone();
            }
            if !seen.insert(stage.id.clone()) {
                return Err(OverworldError::DuplicateStageId(stage.id.clone()));
            }
            if stage.tile.0 >= width || stage.tile.1 >= height {
                return Err(OverworldError::InvalidStageLine(format!(
                    "out of bounds: {:?}",
                    stage.tile
                )));
            }
        }
        for stage in &stages {
            let idx = stage.tile.1 * width + stage.tile.0;
            let topmost = if top_tiles[idx] != OverworldTileId::Empty {
                top_tiles[idx]
            } else if overlay_tiles[idx] != OverworldTileId::Empty {
                overlay_tiles[idx]
            } else {
                base_tiles[idx]
            };
            if topmost != OverworldTileId::Stage {
                return Err(OverworldError::InvalidStageLine(format!(
                    "stage '{}' not on stage tile",
                    stage.id
                )));
            }
        }

        // Ensure a default path group exists for path/street tiles.
        if !path_groups.iter().any(|g| g.id == "default") {
            path_groups.push(OverworldPathGroup {
                id: "default".to_owned(),
                locked: false,
                unlock_on_cleared: Vec::new(),
            });
        }

        let mut path_groups_by_tile_final: Vec<Option<String>> = vec![None; width * height];
        for y in 0..height {
            for x in 0..width {
                let id = {
                    let o = overlay_tiles[y * width + x];
                    if o != OverworldTileId::Empty {
                        o
                    } else {
                        base_tiles[y * width + x]
                    }
                };
                if matches!(id, OverworldTileId::Path | OverworldTileId::Street) {
                    let group = path_tiles
                        .get(&(x, y))
                        .cloned()
                        .or_else(|| legend_group_by_tile[y * width + x].clone())
                        .unwrap_or_else(|| "default".to_owned());
                    path_groups_by_tile_final[y * width + x] = Some(group);
                }
            }
        }

        let start = start
            .or_else(|| spawn_points.first().copied())
            .or_else(|| {
                stages
                    .iter()
                    .find(|s| s.id == "1x1" || s.id == "level1")
                    .map(|s| s.tile)
            })
            .or_else(|| stages.first().map(|s| s.tile))
            .ok_or(OverworldError::MissingStart)?;
        if start.0 >= width || start.1 >= height {
            return Err(OverworldError::MissingStart);
        }

        Ok(Self {
            width,
            height,
            base_tiles,
            overlay_tiles,
            top_tiles,
            path_groups_by_tile: path_groups_by_tile_final,
            walkable_overrides,
            spawn_points,
            metadata,
            stages,
            path_groups,
            start,
        })
    }

    pub fn width(&self) -> usize {
        self.width
    }
    pub fn height(&self) -> usize {
        self.height
    }
    pub fn base_tile(&self, x: usize, y: usize) -> OverworldTileId {
        if x >= self.width || y >= self.height {
            OverworldTileId::Empty
        } else {
            self.base_tiles[y * self.width + x]
        }
    }
    pub fn overlay_tile(&self, x: usize, y: usize) -> OverworldTileId {
        if x >= self.width || y >= self.height {
            OverworldTileId::Empty
        } else {
            self.overlay_tiles[y * self.width + x]
        }
    }
    pub fn top_tile(&self, x: usize, y: usize) -> OverworldTileId {
        if x >= self.width || y >= self.height {
            OverworldTileId::Empty
        } else {
            self.top_tiles[y * self.width + x]
        }
    }
    /// Topmost non-empty tile (top over overlay over base).
    pub fn tile(&self, x: usize, y: usize) -> OverworldTileId {
        let t = self.top_tile(x, y);
        if t != OverworldTileId::Empty {
            return t;
        }
        let o = self.overlay_tile(x, y);
        if o != OverworldTileId::Empty {
            o
        } else {
            self.base_tile(x, y)
        }
    }
    pub fn def_at(&self, x: usize, y: usize) -> &'static OverworldTileDef {
        super::tile::def_by_id(self.tile(x, y))
    }
    pub fn stage_at(&self, x: usize, y: usize) -> Option<&OverworldStageDef> {
        self.stages.iter().find(|s| s.tile == (x, y))
    }
    pub fn stage_by_id(&self, id: &str) -> Option<&OverworldStageDef> {
        self.stages.iter().find(|s| s.id == id)
    }
    pub fn path_group_for_tile(&self, x: usize, y: usize) -> Option<&OverworldPathGroup> {
        let id = self.path_groups_by_tile.get(y * self.width + x)?.as_ref()?;
        self.path_groups.iter().find(|g| &g.id == id)
    }

    pub fn is_spawn_point(&self, x: usize, y: usize) -> bool {
        self.spawn_points.contains(&(x, y))
    }

    pub fn is_walkable(
        &self,
        x: usize,
        y: usize,
        cleared: &std::collections::BTreeSet<String>,
    ) -> bool {
        if self.is_spawn_point(x, y) {
            return true;
        }
        let top = self.top_tile(x, y);
        let overlay = self.overlay_tile(x, y);
        let base = self.base_tile(x, y);
        let id = if top != OverworldTileId::Empty {
            top
        } else if overlay != OverworldTileId::Empty {
            overlay
        } else {
            base
        };
        let def = super::tile::def_by_id(id);

        if def.id == OverworldTileId::Mountain
            || self.overlay_tile(x, y) == OverworldTileId::Mountain
            || self.top_tile(x, y) == OverworldTileId::Mountain
        {
            return false;
        }

        if def.id == OverworldTileId::Stage
            || self.overlay_tile(x, y) == OverworldTileId::Stage
            || self.top_tile(x, y) == OverworldTileId::Stage
        {
            return self.stage_at(x, y).is_some();
        }
        if matches!(id, OverworldTileId::Path | OverworldTileId::Street) {
            if let Some(group) = self.path_group_for_tile(x, y) {
                return !group.is_locked(cleared);
            }
            return self
                .walkable_overrides
                .get(y * self.width + x)
                .copied()
                .flatten()
                .unwrap_or(def.walkable);
        }
        if let Some(w) = self
            .walkable_overrides
            .get(y * self.width + x)
            .copied()
            .flatten()
        {
            return w;
        }
        if top != OverworldTileId::Empty || overlay != OverworldTileId::Empty {
            return def.walkable;
        }
        def.walkable
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct LegendStageMeta {
    id: String,
    level: String,
    name: String,
    description: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct LegendMeta {
    tile: OverworldTileId,
    base: Option<OverworldTileId>,
    overlay: Option<OverworldTileId>,
    top: Option<OverworldTileId>,
    group: Option<String>,
    stage: Option<LegendStageMeta>,
    spawn: bool,
    walkable: Option<bool>,
}

fn parse_legend_value(value: &str) -> Result<LegendMeta, OverworldError> {
    let parts: Vec<&str> = value.split_whitespace().collect();
    if parts.is_empty() {
        return Err(OverworldError::UnknownLegendValue(value.to_owned()));
    }

    let mut base: Option<OverworldTileId> = None;
    let mut overlay_layers: Vec<OverworldTileId> = Vec::new();
    let mut top: Option<OverworldTileId> = None;
    let mut id = OverworldTileId::Empty;

    // Collect leading tile/layer names (no '=') as stack: base [overlay] [top].
    let mut tile_names: Vec<String> = Vec::new();
    let mut prop_start = 0usize;
    for (i, part) in parts.iter().enumerate() {
        let token = part.trim().trim_end_matches(',').to_owned();
        if token.is_empty() {
            continue;
        }
        let lower = token.to_ascii_lowercase();
        if lower.starts_with("base:")
            || lower.starts_with("layer:")
            || lower.starts_with("overlay:")
            || lower.starts_with("top:")
            || token.contains('=')
        {
            prop_start = i;
            break;
        }
        if def_by_name(token.strip_prefix("ow:").unwrap_or(&token)).is_some() {
            tile_names.push(token);
            prop_start = i + 1;
        } else if tile_names.is_empty() {
            return Err(OverworldError::UnknownLegendValue(token));
        } else {
            prop_start = i;
            break;
        }
        if i + 1 == parts.len() {
            prop_start = parts.len();
        }
    }

    if tile_names.is_empty() {
        // No leading tile name; allow pure prop form like "base:grass layer:path ..."
    } else if tile_names.len() == 1 {
        // Old style: single tile name, role decided by tile type/defaults unless props override.
        let def = def_by_name(tile_names[0].strip_prefix("ow:").unwrap_or(&tile_names[0]))
            .ok_or_else(|| OverworldError::UnknownLegendValue(tile_names[0].clone()))?;
        id = def.id;
    } else {
        // New style stack: "grass path stage" => base grass, overlay path, top stage.
        let ids: Vec<OverworldTileId> = tile_names
            .iter()
            .filter_map(|n| def_by_name(n.strip_prefix("ow:").unwrap_or(n)).map(|d| d.id))
            .collect();
        if let Some(first) = ids.first().copied() {
            base = Some(first);
            id = first;
        }
        for t in ids.iter().copied().skip(1) {
            if t == OverworldTileId::Stage {
                top = Some(OverworldTileId::Stage);
                id = OverworldTileId::Stage;
            } else {
                overlay_layers.push(t);
                if top.is_none() {
                    id = t;
                }
            }
        }
    }

    let mut group = None;
    let mut stage = LegendStageMeta::default();
    let mut has_stage_meta = false;
    let mut spawn = false;
    let mut walkable: Option<bool> = None;

    for part in parts.iter().skip(prop_start) {
        let part = part.trim().trim_end_matches(',');
        if part.is_empty() {
            continue;
        }

        let (k_raw, v_raw) = if let Some((k, v)) = part.split_once('=') {
            (k, v)
        } else if let Some((k, v)) = part.split_once(':') {
            (k, v)
        } else {
            continue;
        };
        let k = k_raw.trim().to_ascii_lowercase();
        let val = v_raw.trim().to_owned();
        match k.as_str() {
            "group" => {
                if !val.is_empty() {
                    group = Some(val);
                }
            }
            "id" => {
                stage.id = val;
                has_stage_meta = true;
            }
            "level" => {
                stage.level = val;
                has_stage_meta = true;
            }
            "name" | "label" => {
                stage.name = val;
                has_stage_meta = true;
            }
            "description" | "desc" => {
                stage.description = val;
                has_stage_meta = true;
            }
            "spawn" => {
                spawn = matches!(val.to_ascii_lowercase().as_str(), "true" | "1" | "yes");
            }
            "walkable" | "wakable" => {
                walkable = Some(matches!(
                    val.to_ascii_lowercase().as_str(),
                    "true" | "1" | "yes"
                ));
            }
            "base" => {
                if let Some(def) = def_by_name(val.strip_prefix("ow:").unwrap_or(&val)) {
                    base = Some(def.id);
                }
            }
            "overlay" | "layer" => {
                if let Some(def) = def_by_name(val.strip_prefix("ow:").unwrap_or(&val)) {
                    if def.id == OverworldTileId::Stage {
                        top = Some(OverworldTileId::Stage);
                        id = OverworldTileId::Stage;
                    } else {
                        overlay_layers.push(def.id);
                        if top.is_none() {
                            id = def.id;
                        }
                    }
                }
            }
            "top" => {
                if let Some(def) = def_by_name(val.strip_prefix("ow:").unwrap_or(&val)) {
                    top = Some(def.id);
                    id = def.id;
                }
            }
            _ => {}
        }
    }

    // For single-tile old-style defs, preserve role inference from the tile itself.
    if tile_names.len() == 1 && base.is_none() && top.is_none() && overlay_layers.is_empty() {
        // keep id only; map builder applies base/overlay defaults.
    } else {
        if base.is_none()
            && (!overlay_layers.is_empty() || top.is_some() || id != OverworldTileId::Empty)
        {
            // If a single tile was specified and props gave it a role, default base to grass.
            base = Some(OverworldTileId::Grass);
        }
        if base.is_none() && id != OverworldTileId::Empty {
            base = Some(id);
        }
    }

    // Fold stacked overlays into (overlay, top) slots.
    let mut overlay: Option<OverworldTileId> = None;
    if !overlay_layers.is_empty() {
        overlay = Some(overlay_layers.remove(0));
        if top.is_none() && !overlay_layers.is_empty() {
            top = Some(*overlay_layers.last().unwrap());
        }
    }

    if top == Some(OverworldTileId::Stage) {
        id = OverworldTileId::Stage;
    } else if let Some(t) = top {
        id = t;
    } else if let Some(o) = overlay {
        if id == OverworldTileId::Empty || (base == Some(id) && tile_names.len() > 1) {
            id = o;
        }
    } else if let Some(b) = base {
        if id == OverworldTileId::Empty {
            id = b;
        }
    }

    let stage = if has_stage_meta { Some(stage) } else { None };
    Ok(LegendMeta {
        tile: id,
        base,
        overlay,
        top,
        group,
        stage,
        spawn,
        walkable,
    })
}

fn parse_coord(s: &str) -> Option<(usize, usize)> {
    let (a, b) = s.split_once(',')?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
}

fn parse_path_group_line(line: &str) -> Result<OverworldPathGroup, OverworldError> {
    // Formats:
    // - group_id: locked=true unlock_on_cleared=level1,level2
    // - group_id locked=true unlock_on_cleared=level1,level2
    let (id, rest) = if let Some((id, rest)) = line.split_once(':') {
        (id.trim().to_owned(), rest.trim().to_owned())
    } else {
        let mut parts = line.split_whitespace();
        let id = parts.next().unwrap_or_default().trim().to_owned();
        let rest = parts.collect::<Vec<_>>().join(" ");
        (id, rest)
    };
    if id.is_empty() {
        return Err(OverworldError::InvalidStageLine(line.to_owned()));
    }
    let mut locked = false;
    let mut unlock_on_cleared: Vec<String> = Vec::new();
    for part in rest.split_whitespace() {
        let Some((k, v)) = part.split_once('=') else {
            continue;
        };
        match k.trim().to_ascii_lowercase().as_str() {
            "locked" => {
                locked = matches!(v.trim().to_ascii_lowercase().as_str(), "true" | "1" | "yes")
            }
            "unlock_on_cleared" | "unlock_on_clear" | "unlock_when_cleared" | "when_cleared" => {
                unlock_on_cleared = v
                    .split(',')
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_owned())
                    .collect();
            }
            _ => {}
        }
    }
    Ok(OverworldPathGroup {
        id,
        locked,
        unlock_on_cleared,
    })
}

fn parse_path_tile_line(line: &str) -> Result<((usize, usize), String), OverworldError> {
    // Format: col,row: group=group_id  (or just col,row: group_id)
    let (coord, rest) = line
        .split_once(':')
        .ok_or_else(|| OverworldError::InvalidStageLine(line.to_owned()))?;
    let tile =
        parse_coord(coord).ok_or_else(|| OverworldError::InvalidStageLine(line.to_owned()))?;
    let rest = rest.trim();
    let group = if let Some((k, v)) = rest.split_once('=') {
        if k.trim().eq_ignore_ascii_case("group") {
            v.trim().to_owned()
        } else {
            rest.to_owned()
        }
    } else {
        rest.to_owned()
    };
    if group.is_empty() {
        return Err(OverworldError::InvalidStageLine(line.to_owned()));
    }
    Ok((tile, group))
}

fn parse_stage_line(line: &str) -> Result<OverworldStageDef, OverworldError> {
    // Format: col,row: id=level1 level=assets/levels/level1.txt name=1-1 unlock=a,b
    let (coord, rest) = line
        .split_once(':')
        .ok_or_else(|| OverworldError::InvalidStageLine(line.to_owned()))?;
    let tile =
        parse_coord(coord).ok_or_else(|| OverworldError::InvalidStageLine(line.to_owned()))?;
    let mut id = String::new();
    let mut level = String::new();
    let mut name = String::new();
    let mut description = String::new();
    let mut unlock_requires: Vec<String> = Vec::new();
    for part in rest.split_whitespace() {
        let Some((k, v)) = part.split_once('=') else {
            continue;
        };
        match k.trim().to_ascii_lowercase().as_str() {
            "id" => id = v.trim().to_owned(),
            "level" => level = v.trim().to_owned(),
            "name" | "label" => name = v.trim().to_owned(),
            "description" | "desc" => description = v.trim().to_owned(),
            "unlock" | "requires" => {
                unlock_requires = v
                    .split(',')
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_owned())
                    .collect();
            }
            _ => {}
        }
    }
    if level.is_empty() {
        return Err(OverworldError::InvalidStageLine(line.to_owned()));
    }
    if id.is_empty() {
        id = filename_stem(&level);
    }
    if name.is_empty() {
        name = id.clone();
    }
    Ok(OverworldStageDef {
        tile,
        id,
        level,
        name,
        description,
        unlock_requires,
    })
}

fn filename_stem(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    let name = name.rsplit('\\').next().unwrap_or(name);
    name.strip_suffix(".txt")
        .or_else(|| name.strip_suffix(".tmx"))
        .unwrap_or(name)
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    const MAP: &str = r#"
name: World 1
world: green_hills

[legend]
. = ow:grass
p = ow:path
1 = ow:stage
2 = ow:stage

[stages]
2,1: id=level1 level=assets/levels/level1.txt name=1-1 unlock=
3,1: level=assets/levels/level2.txt name=1-2 unlock=level1

[map]
.....
.p12.
.....
"#;

    #[test]
    fn parse_overworld_and_stage_id_defaults_from_filename() {
        let map = OverworldMap::parse(MAP).unwrap();
        assert_eq!(map.stages.len(), 2);
        assert_eq!(map.stages[0].id, "level1");
        assert_eq!(map.stages[1].id, "level2"); // default from filename
        assert_eq!(map.stages[1].unlock_requires, vec!["level1".to_owned()]);
    }

    #[test]
    fn stages_are_always_walkable_but_paths_can_be_locked() {
        let map = OverworldMap::parse(MAP).unwrap();
        let cleared = BTreeSet::new();
        // stages are not locked anymore
        assert!(map.is_walkable(2, 1, &cleared));
        assert!(map.is_walkable(3, 1, &cleared));
    }

    #[test]
    fn spawn_point_can_be_declared_in_legend() {
        const MAP: &str = r#"
[legend]
. = ow:grass
p = ow:path
H = ow:house spawn=true
1 = ow:stage id=level1 level=assets/levels/level1.txt name=1

[map]
Hp1
"#;
        let map = OverworldMap::parse(MAP).unwrap();
        assert_eq!(map.start, (0, 0));
        assert!(map.is_walkable(0, 0, &BTreeSet::new())); // house spawn is walkable
        assert!(map.is_walkable(1, 0, &BTreeSet::new())); // path
        assert!(map.is_walkable(2, 0, &BTreeSet::new())); // stage
    }

    #[test]
    fn stages_can_be_declared_by_char() {
        const MAP: &str = r#"
[legend]
. = ow:grass
a = ow:path group=after_level1
1 = ow:stage id=level1 level=assets/levels/level1.txt name=1
2 = ow:stage id=level2 level=assets/levels/level2.txt name=2

[path_groups]
after_level1: locked=true unlock_on_cleared=level1

[map]
1a2
"#;
        let map = OverworldMap::parse(MAP).unwrap();
        assert_eq!(map.stages.len(), 2);
        assert_eq!(map.stages[0].id, "level1");
        assert_eq!(map.stages[0].tile, (0, 0));
        assert_eq!(map.stages[1].id, "level2");
        assert_eq!(map.stages[1].tile, (2, 0));
    }

    #[test]
    fn legend_chars_can_define_path_groups() {
        const MAP: &str = r#"
[legend]
. = ow:grass
p = ow:path
a = ow:path group=after_level1
S = ow:stage

[stages]
0,0: id=level1 level=assets/levels/level1.txt name=1
2,0: id=level2 level=assets/levels/level2.txt name=2

[path_groups]
after_level1: locked=true unlock_on_cleared=level1

[map]
SaS
"#;
        let map = OverworldMap::parse(MAP).unwrap();
        let mut cleared = BTreeSet::new();
        assert!(!map.is_walkable(1, 0, &cleared));
        cleared.insert("level1".to_owned());
        assert!(map.is_walkable(1, 0, &cleared));
    }

    #[test]
    fn path_groups_unlock_when_level_is_cleared() {
        const MAP: &str = r#"
[legend]
. = ow:grass
p = ow:path
S = ow:stage

[stages]
0,0: id=level1 level=assets/levels/level1.txt name=1
2,0: id=level2 level=assets/levels/level2.txt name=2

[path_groups]
start: locked=false
after_level1: locked=true unlock_on_cleared=level1

[paths]
1,0: group=after_level1

[map]
SpS
"#;
        let map = OverworldMap::parse(MAP).unwrap();
        let mut cleared = BTreeSet::new();
        assert!(map.is_walkable(0, 0, &cleared)); // stage 1 (start)
        assert!(!map.is_walkable(1, 0, &cleared)); // locked path
        cleared.insert("level1".to_owned());
        assert!(map.is_walkable(1, 0, &cleared)); // unlocked by event (level cleared)
        assert!(map.is_walkable(2, 0, &cleared)); // next stage reachable after clear
    }
}
