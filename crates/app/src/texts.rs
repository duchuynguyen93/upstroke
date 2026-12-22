//! Every UI string, in two languages (Tiếng Việt, English).
//!
//! Static strings are declared once in `strings!` with BOTH versions, so a missing translation is
//! a compile error. Strings with parameters live in `texts/dynamic.rs`. The language is a global:
//! `render` calls `texts::t().name` and a language change repaints at once.
//! Pattern copied from duchuynguyen93/assay texts.rs (MIT).

mod dynamic;

use std::sync::atomic::{AtomicU8, Ordering};

pub use dynamic::*;

use crate::settings::LangPref;

/// Picks the wording of a string that names something only one system has.
const MAC: bool = cfg!(target_os = "macos");
pub const APP_NAME: &str = "Upstroke";
pub const NO_DATA: &str = "—";
/// Name of the made-up saved sound of `--demo`.
pub const DEMO_CUSTOM: &str = "Bàn làm việc";
pub const LANG_VI: &str = "Tiếng Việt";
pub const LANG_EN: &str = "English";
/// Licence and attribution text shown in the app; the same file ships in the repository.
pub const LICENCES: &str = include_str!("../../../THIRD-PARTY.md");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Vi,
    En,
}

static LANG: AtomicU8 = AtomicU8::new(0);

pub fn lang() -> Lang {
    if LANG.load(Ordering::Relaxed) == 1 {
        Lang::En
    } else {
        Lang::Vi
    }
}

pub fn set_lang(l: Lang) {
    LANG.store(u8::from(l == Lang::En), Ordering::Relaxed);
}

/// `vi*` is Tiếng Việt, any other (or unreadable) locale is English.
pub fn lang_from_locale(locale: Option<&str>) -> Lang {
    match locale {
        Some(l) if l.trim().to_ascii_lowercase().starts_with("vi") => Lang::Vi,
        _ => Lang::En,
    }
}

/// The language to use for the saved preference (and the system locale when set to auto).
pub fn resolve(pref: LangPref) -> Lang {
    match pref {
        LangPref::Vi => Lang::Vi,
        LangPref::En => Lang::En,
        LangPref::Auto => lang_from_locale(sys_locale::get_locale().as_deref()),
    }
}

/// Pick the expression for the current language; only that one is evaluated.
macro_rules! tr {
    ($vi:expr, $en:expr) => {
        match $crate::texts::lang() {
            $crate::texts::Lang::Vi => $vi,
            $crate::texts::Lang::En => $en,
        }
    };
}
pub(crate) use tr;

macro_rules! strings {
    ($($name:ident: $vi:expr, $en:expr;)*) => {
        /// Static strings of one language.
        pub struct Texts {
            $(pub $name: &'static str,)*
        }

        const VI: Texts = Texts { $($name: $vi,)* };
        const EN: Texts = Texts { $($name: $en,)* };

        #[cfg(test)]
        fn all_fields(t: &Texts) -> Vec<(&'static str, &'static str)> {
            vec![$((stringify!($name), t.$name),)*]
        }
    };
}

/// Strings of the current language.
pub fn t() -> &'static Texts {
    match lang() {
        Lang::Vi => &VI,
        Lang::En => &EN,
    }
}

strings! {
    bar_quit: "Thoát Upstroke", "Quit Upstroke";
    bar_edit: "Sửa", "Edit";
    bar_cut: "Cắt", "Cut";
    bar_copy: "Sao chép", "Copy";
    bar_paste: "Dán", "Paste";
    bar_select_all: "Chọn tất cả", "Select All";
    bar_window: "Cửa sổ", "Window";
    bar_minimise: "Thu nhỏ", "Minimise";
    bar_close: "Đóng cửa sổ", "Close Window";
    bar_help: "Trợ giúp", "Help";

    tray_tooltip: "Upstroke: tiếng bàn phím cơ", "Upstroke: keyboard sounds";
    tray_enabled: "Bật tiếng", "Sounds on";
    tray_sounds: "Kiểu tiếng", "Sound";
    tray_open: "Mở Upstroke", "Open Upstroke";
    tray_quit: "Thoát", "Quit";

    group_recorded: "Thu âm thật", "Recorded";
    group_synth: "Tổng hợp", "Synthesised";
    group_custom: "Tiếng của tôi", "My sounds";
    group_packs: "Gói đã nhập", "Imported packs";
    import_pack: "Nhập gói tiếng…", "Import a pack…";
    import_prompt: "Chọn thư mục gói tiếng", "Choose a sound pack folder";
    rename: "Đổi tên", "Rename";
    delete: "Xoá", "Delete";

    save_as: "Lưu thành…", "Save as…";
    reset: "Đặt lại", "Reset";
    modified: "Đã chỉnh", "Modified";
    on: "Đang bật", "On";
    off: "Đang tắt", "Off";
    listen_start: "Nghe thử", "Listen";
    listen_stop: "Dừng", "Stop";
    compare: "So sánh", "Compare";
    compare_alternate: "Luân phiên", "Alternate";
    compare_end: "Kết thúc so sánh", "End";
    compare_pick_b: "Chọn một tiếng bên trái", "Pick a sound on the left";
    reset_hint: "Bấm đúp để đặt lại", "Double-click to reset";

    st_ready: "Sẵn sàng", "Ready";
    st_starting: "Đang khởi động", "Starting";
    st_sleeping: "Đang nghỉ", "Sleeping";
    st_no_permission: "Chưa được cấp quyền", "No permission";
    st_muted: "Tạm im vì micro đang dùng", "Paused by mic";
    st_off: "Đã tắt", "Off";
    st_error: "Có lỗi", "Error";
    warn_wireless: "Bluetooth và AirPlay thường trễ thêm 100–250 ms. Nên dùng tai nghe cắm dây hoặc loa trong máy.", "Bluetooth and AirPlay typically add 100–250 ms. Use wired headphones or the built-in speakers.";
    warn_virtual: "Đang ra thiết bị ảo: âm thanh đi qua một phần mềm khác trước khi đến loa.", "Virtual output: sound passes through another app first.";
    secure_note:
        if MAC { "Đang có ô nhập mật khẩu nên macOS giấu phím với mọi ứng dụng." } else { "Đang có ô nhập mật khẩu nên hệ thống giấu phím với mọi ứng dụng." },
        if MAC { "A password field is open, so macOS hides keys from every app." } else { "A password field is open, so the system hides keys from every app." };

    perm_text:
        if MAC { "macOS cần quyền Input Monitoring để Upstroke biết KHI NÀO bạn gõ phím. Phím bạn gõ không bao giờ được lưu hay gửi đi." } else { "Upstroke cần được phép biết KHI NÀO bạn gõ phím. Phím bạn gõ không bao giờ được lưu hay gửi đi." },
        if MAC { "macOS asks for Input Monitoring so Upstroke knows WHEN a key is pressed. Keys are never stored or sent." } else { "Upstroke needs to know WHEN a key is pressed. Keys are never stored or sent." };
    perm_allow: "Cho phép…", "Allow…";
    restart_text:
        if MAC { "Đã có quyền nhưng chưa nghe được phím. Hãy thoát rồi mở lại ứng dụng." } else { "Chưa nghe được phím. Hãy thoát rồi mở lại ứng dụng." },
        if MAC { "Permission is granted but keys still cannot be heard. Quit and reopen the app." } else { "Keys cannot be heard. Quit and reopen the app." };
    restart: "Thoát và mở lại", "Quit and reopen";

    tab_switch: "Switch", "Switch";
    tab_board: "Bàn phím", "Board";
    tab_mix: "Chỉnh âm", "Mix";
    tab_output: "Đầu ra", "Output";
    fixed_recording: "Tiếng này là bản thu từ bàn phím thật nên không chỉnh được switch và bàn phím; hãy dùng thẻ Chỉnh âm.", "This sound is recorded from a real keyboard, so its switch and board cannot be changed. Use the Mix tab.";
    fixed_pack: "Tiếng này lấy từ gói âm thanh đã thu nên không chỉnh được switch và bàn phím; hãy dùng thẻ Chỉnh âm.", "This sound comes from a recorded pack, so its switch and board cannot be changed. Use the Mix tab.";

    tight: "Vào tiếng ngay", "Instant attack";
    tight_hint: "Bản thu có một tiếng chạm nhẹ 10–35 ms trước tiếng va lớn; bật để bỏ qua cho tiếng kêu ngay khi gõ.", "Recordings have a light touch 10–35 ms before the loud contact; this skips it so the sound feels immediate.";

    kind: "Loại switch", "Switch type";
    kind_linear: "Linear", "Linear";
    kind_tactile: "Tactile", "Tactile";
    kind_clicky: "Clicky", "Clicky";
    kind_buckling: "Lò xo gập", "Buckling";
    kind_dome: "Màng cao su", "Rubber dome";
    plate: "Tấm plate", "Plate";
    plate_pc: "Polycarbonate", "Polycarbonate";
    plate_pom: "POM", "POM";
    plate_fr4: "FR4", "FR4";
    plate_alu: "Nhôm", "Aluminium";
    plate_brass: "Đồng thau", "Brass";
    caps: "Keycap", "Keycaps";
    caps_abs: "ABS", "ABS";
    caps_pbt: "PBT", "PBT";
    caps_ceramic: "Gốm", "Ceramic";

    k_click: "Tiếng click", "Click";
    k_click_tone: "Cao độ click", "Click tone";
    k_hardness: "Lực chạm đáy", "Bottom-out";
    k_spring: "Tiếng lò xo", "Spring ring";
    k_scratch: "Độ sạn", "Scratch";
    k_body: "Độ trầm đục", "Body";
    k_hollow: "Độ rỗng vỏ", "Hollow case";
    k_foam: "Foam tiêu âm", "Foam";
    k_rattle: "Rung stab", "Stabiliser rattle";
    k_thump: "Đầm cho loa laptop", "Laptop thump";
    k_pitch: "Cao độ", "Pitch";
    k_decay: "Độ ngân", "Decay";
    k_bass: "Âm trầm", "Bass";
    k_mid: "Âm giữa", "Mid";
    k_treble: "Âm cao", "Treble";
    k_release: "Tiếng nhả phím", "Key release";
    k_variation: "Độ ngẫu nhiên", "Variation";
    k_dynamics: "Theo tốc độ gõ", "Dynamics";
    k_width: "Độ rộng stereo", "Stereo width";
    k_room: "Vang phòng", "Room";
    k_volume: "Âm lượng", "Volume";

    device: "Thiết bị phát", "Output device";
    device_default: "Theo hệ thống", "System default";
    latency_mode: "Chế độ độ trễ", "Latency mode";
    lat_realtime: "Tức thì · 32", "Realtime · 32";
    lat_balanced: "Cân bằng · 128", "Balanced · 128";
    lat_saver: "Tiết kiệm · 512", "Saver · 512";
    idle: "Nghỉ khi không gõ", "Sleep when idle";
    idle_hint:
        if MAC { "Luồng âm thanh đang chạy giữ Mac thức và tốn một ít pin." } else { "Luồng âm thanh đang chạy giữ máy thức và tốn một ít pin." },
        if MAC { "A running stream keeps the Mac awake and uses a little power." } else { "A running stream keeps the computer awake and uses a little power." };
    idle_15s: "15 giây", "15 s";
    idle_1m: "1 phút", "1 min";
    idle_5m: "5 phút", "5 min";
    idle_never: "Không", "Never";
    quiet_mic: "Im khi micro đang dùng", "Quiet while the mic is in use";
    autostart: "Mở khi đăng nhập", "Start at login";
    autostart_unbundled:
        if MAC { "Chỉ dùng được với bản Upstroke.app." } else { "Chỉ dùng được với bản đã cài đặt." },
        if MAC { "Only works from Upstroke.app." } else { "Only works from the installed app." };
    hide_dock: "Ẩn biểu tượng ở Dock", "Hide the Dock icon";
    language: "Ngôn ngữ", "Language";
    theme: "Giao diện", "Appearance";
    auto: "Tự động", "Automatic";
    dark: "Tối", "Dark";
    light: "Sáng", "Light";
    about: "Giới thiệu", "About";
    attribution: "Âm thu thật lấy từ Mechvibes (https://mechvibes.com), giấy phép CC BY 4.0.", "Recorded sounds from Mechvibes (https://mechvibes.com), CC BY 4.0.";
    licences: "Giấy phép", "Licences";
    guide_faq: "Hướng dẫn và hỏi đáp", "Guide and FAQ";
    guide: "Hướng dẫn", "Guide";

    dlg_save_title: "Lưu thành tiếng mới", "Save as a new sound";
    dlg_rename_title: "Đổi tên", "Rename";
    dlg_name: "Tên tiếng", "Sound name";
    dlg_save: "Lưu", "Save";
    dlg_delete_title: "Xoá tiếng này?", "Delete this sound?";
    cancel: "Huỷ", "Cancel";
    close: "Đóng", "Close";
    dismiss: "Bỏ qua", "Dismiss";

    perm_text_linux: "Để nghe được lúc bạn gõ, thêm bạn vào nhóm input: sudo usermod -aG input $USER, rồi đăng xuất và đăng nhập lại. Lưu ý: khi đó mọi chương trình bạn chạy đều đọc được bàn phím. Upstroke không lưu hay gửi phím.", "To hear you type, add yourself to the input group: sudo usermod -aG input $USER, then log out and in. Note: this lets every program you run read the keyboard. Upstroke never stores or sends keys.";
    perm_copy: "Sao chép lệnh", "Copy command";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_string_is_empty_and_presets_are_named() {
        for t in [&VI, &EN] {
            for (name, value) in all_fields(t) {
                assert!(!value.is_empty(), "{name}");
            }
        }
        for id in upstroke_sound::presets::IDS {
            let (name, desc) = preset(id);
            assert!(name != id && !desc.is_empty(), "{id}");
        }
    }

    #[test]
    fn the_guide_opens_in_the_app_language() {
        // No other test changes the language.
        for (lang, page, part) in [
            (Lang::En, "guide.md", "#import-a-sound-pack"),
            (
                Lang::Vi,
                "guide.vi.md",
                "#nh%E1%BA%ADp-g%C3%B3i-ti%E1%BA%BFng",
            ),
        ] {
            set_lang(lang);
            assert!(guide_url(false).ends_with(page));
            assert!(guide_url(true).ends_with(&format!("{page}{part}")));
            assert!(guide_url(true).is_ascii());
        }
    }

    #[test]
    fn locale_picks_the_language() {
        assert_eq!(lang_from_locale(Some("vi-VN")), Lang::Vi);
        assert_eq!(lang_from_locale(Some("en-US")), Lang::En);
        assert_eq!(lang_from_locale(None), Lang::En);
    }
}
