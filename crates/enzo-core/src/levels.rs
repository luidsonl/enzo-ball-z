//! Níveis embutidos no binário (sem IO no core).

pub const LEVEL_1: &str = include_str!("../../../assets/levels/1x1.txt");
pub const LEVEL_2: &str = include_str!("../../../assets/levels/1x2.txt");
pub const LEVEL_3: &str = include_str!("../../../assets/levels/1x3.txt");
pub const LEVEL_4: &str = include_str!("../../../assets/levels/1x4.txt");
pub const LEVEL_5: &str = include_str!("../../../assets/levels/1x5.txt");
pub const LEVEL_6: &str = include_str!("../../../assets/levels/1x6.txt");
pub const LEVEL_7: &str = include_str!("../../../assets/levels/1x7.txt");
pub const LEVEL_8: &str = include_str!("../../../assets/levels/1x8.txt");
pub const SANDBOX_LEVEL: &str = include_str!("../../../assets/levels/sandbox_flat.txt");

pub fn level_by_source(source: &str) -> Option<&'static str> {
    match source.trim() {
        "assets/levels/1x1.txt" | "1x1" | "level1" | "LEVEL_1" => Some(LEVEL_1),
        "assets/levels/1x2.txt" | "1x2" | "level2" | "LEVEL_2" => Some(LEVEL_2),
        "assets/levels/1x3.txt" | "1x3" | "level3" | "LEVEL_3" => Some(LEVEL_3),
        "assets/levels/1x4.txt" | "1x4" | "level4" | "LEVEL_4" => Some(LEVEL_4),
        "assets/levels/1x5.txt" | "1x5" | "level5" | "LEVEL_5" => Some(LEVEL_5),
        "assets/levels/1x6.txt" | "1x6" | "level6" | "LEVEL_6" => Some(LEVEL_6),
        "assets/levels/1x7.txt" | "1x7" | "level7" | "LEVEL_7" => Some(LEVEL_7),
        "assets/levels/1x8.txt" | "1x8" | "level8" | "LEVEL_8" => Some(LEVEL_8),
        _ => None,
    }
}
