//! Níveis embutidos no binário (sem IO no core).

pub const LEVEL_1X1: &str = include_str!("../../../assets/levels/1x1.txt");
pub const LEVEL_1X2: &str = include_str!("../../../assets/levels/1x2.txt");
pub const LEVEL_1X3: &str = include_str!("../../../assets/levels/1x3.txt");
pub const LEVEL_1X4: &str = include_str!("../../../assets/levels/1x4.txt");
pub const LEVEL_1X5: &str = include_str!("../../../assets/levels/1x5.txt");
pub const LEVEL_1X6: &str = include_str!("../../../assets/levels/1x6.txt");
pub const LEVEL_1X7: &str = include_str!("../../../assets/levels/1x7.txt");
pub const LEVEL_1X8: &str = include_str!("../../../assets/levels/1x8.txt");
pub const LEVEL_SANDBOX_FLAT: &str = include_str!("../../../assets/levels/sandbox_flat.txt");

// Backward-compatible aliases.
pub const LEVEL_1: &str = LEVEL_1X1;
pub const LEVEL_2: &str = LEVEL_1X2;
pub const LEVEL_3: &str = LEVEL_1X3;
pub const LEVEL_4: &str = LEVEL_1X4;
pub const LEVEL_5: &str = LEVEL_1X5;
pub const LEVEL_6: &str = LEVEL_1X6;
pub const LEVEL_7: &str = LEVEL_1X7;
pub const LEVEL_8: &str = LEVEL_1X8;
pub const SANDBOX_LEVEL: &str = LEVEL_SANDBOX_FLAT;

pub fn level_by_source(source: &str) -> Option<&'static str> {
    match source.trim() {
        "assets/levels/1x1.txt" | "1x1" | "level1" => Some(LEVEL_1X1),
        "assets/levels/1x2.txt" | "1x2" | "level2" => Some(LEVEL_1X2),
        "assets/levels/1x3.txt" | "1x3" | "level3" => Some(LEVEL_1X3),
        "assets/levels/1x4.txt" | "1x4" | "level4" => Some(LEVEL_1X4),
        "assets/levels/1x5.txt" | "1x5" | "level5" => Some(LEVEL_1X5),
        "assets/levels/1x6.txt" | "1x6" | "level6" => Some(LEVEL_1X6),
        "assets/levels/1x7.txt" | "1x7" | "level7" => Some(LEVEL_1X7),
        "assets/levels/1x8.txt" | "1x8" | "level8" => Some(LEVEL_1X8),
        "assets/levels/sandbox_flat.txt" | "sandbox_flat" | "SANDBOX_LEVEL" => Some(LEVEL_SANDBOX_FLAT),
        _ => None,
    }
}

pub const LEVEL_IDS: &[&str] = &[
    "1x1",
    "1x2",
    "1x3",
    "1x4",
    "1x5",
    "1x6",
    "1x7",
    "1x8",
];
