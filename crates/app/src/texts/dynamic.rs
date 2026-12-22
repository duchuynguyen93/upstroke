//! Strings with parameters.

use super::tr;

/// (name, one-line description) of a synthesised preset. Descriptions stay short: one line in the
/// sidebar.
pub fn preset(id: &str) -> (&str, &'static str) {
    match id {
        "deep_thock" => tr!(
            ("Thock trầm", "Trầm, đầm, ít vang"),
            ("Deep thock", "Low, full and dry")
        ),
        "creamy" => tr!(
            ("Mịn như kem", "Êm, tròn, gọn"),
            ("Creamy", "Smooth and round")
        ),
        "raindrop" => tr!(
            ("Giọt mưa", "Trong, nảy nhẹ"),
            ("Raindrop", "Clear little drops")
        ),
        "crisp_clack" => tr!(
            ("Clack giòn", "Sáng và đanh"),
            ("Crisp clack", "Bright and sharp")
        ),
        "vintage_linear" => tr!(
            ("Linear cổ", "Có lò xo, hơi sạn"),
            ("Vintage linear", "Springy, a bit scratchy")
        ),
        "soft_bump" => tr!(
            ("Khấc nhẹ", "Tactile nhẹ tay"),
            ("Soft bump", "A gentle tactile")
        ),
        "round_bump" => tr!(
            ("Khấc tròn", "Tactile đậm, trầm"),
            ("Round bump", "A deep tactile")
        ),
        "blue_click" => tr!(
            ("Click xanh", "Lách cách, cao"),
            ("Blue click", "High, busy click")
        ),
        "heavy_click" => tr!(
            ("Click nặng", "Click to, chắc"),
            ("Heavy click", "Loud, solid click")
        ),
        "buckling_spring" => tr!(
            ("Lò xo gập", "Kiểu máy tính đời đầu"),
            ("Buckling spring", "Like early computers")
        ),
        "rubber_dome" => tr!(
            ("Màng cao su", "Mềm, đục"),
            ("Rubber dome", "Soft and dull")
        ),
        "quiet_office" => tr!(
            ("Văn phòng", "Nhỏ nhẹ, không phiền ai"),
            ("Quiet office", "Soft, disturbs nobody")
        ),
        other => (other, ""),
    }
}

/// Lines of the latency tooltip.
pub fn latency_detail(pickup: &str, buffer: &str, hardware: &str, xruns: u64) -> String {
    tr!(
        format!(
            "Nhận phím: {pickup}\nBộ đệm: {buffer}\nPhần cứng: {hardware} (cố định theo loa)\nLần hụt âm: {xruns}"
        ),
        format!(
            "Capture and pickup: {pickup}\nBuffer: {buffer}\nHardware: {hardware} (fixed by the speakers)\nDropouts (xruns): {xruns}"
        )
    )
}

pub fn about_version(version: &str) -> String {
    format!("Upstroke {version}")
}

/// The online guide, at its part about importing when `import`.
pub fn guide_url(import: bool) -> String {
    const DOCS: &str = "https://github.com/duchuynguyen93/upstroke/blob/main/docs";
    let (page, part) = tr!(
        ("guide.vi.md", "#nh%E1%BA%ADp-g%C3%B3i-ti%E1%BA%BFng"),
        ("guide.md", "#import-a-sound-pack")
    );
    let part = if import { part } else { "" };
    format!("{DOCS}/{page}{part}")
}

/// Chip of one side of the compare.
pub fn compare_side(letter: &str, name: &str) -> String {
    format!("{letter}  {name}")
}

pub fn confirm_delete(name: &str) -> String {
    tr!(
        format!("“{name}” sẽ bị xoá và không lấy lại được."),
        format!("“{name}” will be deleted for good.")
    )
}

pub fn import_failed(reason: &str) -> String {
    tr!(
        format!("Không nhập được gói tiếng: {reason}"),
        format!("Could not import the pack: {reason}")
    )
}

pub fn sound_failed(reason: &str) -> String {
    tr!(
        format!("Không nạp được tiếng này: {reason}"),
        format!("Could not load this sound: {reason}")
    )
}

/// Said instead of [`key_to_speaker`] where the speaker's own delay is unknown, so the number is not taken for the whole.
pub fn app_delay(ms: f32) -> String {
    tr!(
        format!("Trễ trong app khoảng {ms:.1} ms, chưa tính loa"),
        format!("App delay about {ms:.1} ms, speakers not included")
    )
}

/// Status strip line.
pub fn key_to_speaker(ms: Option<f32>) -> String {
    match ms {
        Some(ms) => tr!(
            format!("Từ phím đến loa khoảng {ms:.1} ms"),
            format!("Key to speaker about {ms:.1} ms")
        ),
        None => tr!(
            format!("Từ phím đến loa: {}", super::NO_DATA),
            format!("Key to speaker: {}", super::NO_DATA)
        ),
    }
}

/// One measured part of the latency.
pub fn millis(ms: Option<f32>) -> String {
    ms.map_or_else(|| super::NO_DATA.to_owned(), |v| format!("{v:.1} ms"))
}
