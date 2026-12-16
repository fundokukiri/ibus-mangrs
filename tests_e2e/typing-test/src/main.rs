// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Gõ tự động: đọc các chuỗi phím từ file (hoặc `--text`) rồi bấm phím thay bạn
//! vào **app đang focus**, với tốc độ chọn được.
//!
//! Không đổi mode, không sửa config, không đọc lại chữ: bạn tự chọn mode trong
//! cửa sổ cài đặt, tool chỉ gõ để bạn xem kết quả.
//!
//! usage:
//!   cargo run --release -- --file cases.txt --speed 60
//!   cargo run --release -- --file cases.txt --speeds 200,60,20
//!   cargo run --release -- --text "xin chaof" --speed 40

use std::os::fd::AsRawFd;
use std::time::Duration;

// ioctl từ linux/uinput.h (giá trị 64-bit, tính bằng _IOW).
const UI_SET_EVBIT: libc::c_ulong = 0x4004_5564;
const UI_SET_KEYBIT: libc::c_ulong = 0x4004_5565;
const UI_DEV_CREATE: libc::c_ulong = 0x5501;

const EV_SYN: u16 = 0x00;
const EV_KEY: u16 = 0x01;
const SYN_REPORT: u16 = 0;

// Mã phím Linux (input-event-codes.h).
const KEY_1: u16 = 2;
const KEY_BACKSPACE: u16 = 14;
const KEY_TAB: u16 = 15;
const KEY_ENTER: u16 = 28;
const KEY_LEFTSHIFT: u16 = 42;
const KEY_SPACE: u16 = 57;
const KEY_LEFTCTRL: u16 = 29;
const KEY_A: u16 = 30;
const KEY_C: u16 = 46;

/// Chờ quanh phím Shift: 4ms thì toolkit chưa kịp thấy modifier.
const SHIFT_SETTLE: Duration = Duration::from_millis(30);

#[repr(C)]
struct InputEvent {
    tv_sec: i64,
    tv_usec: i64,
    type_: u16,
    code: u16,
    value: i32,
}

#[repr(C)]
struct UinputUserDev {
    name: [u8; 80],
    id: [u16; 4],
    ff_effects_max: u32,
    abs: [i32; 256],
}

/// Bàn phím ảo. Tự đăng ký đủ phím cần gõ; không đụng tới thiết bị của engine.
struct Keyboard {
    file: std::fs::File,
}

struct Key {
    code: u16,
    shift: bool,
}

impl Keyboard {
    fn open() -> Option<Self> {
        let file = std::fs::OpenOptions::new()
            .write(true)
            .read(true)
            .open("/dev/uinput")
            .ok()?;
        let fd = file.as_raw_fd();
        let mut codes: Vec<u16> = (KEY_1..KEY_1 + 10).collect();
        codes.extend([KEY_BACKSPACE, KEY_TAB, KEY_ENTER, KEY_LEFTSHIFT, KEY_SPACE]);
        codes.extend(16u16..=53); // Q..P, A..L, Z..M và dấu câu trên hàng đó
        unsafe {
            if libc::ioctl(fd, UI_SET_EVBIT, EV_KEY as libc::c_int) != 0 {
                return None;
            }
            for code in codes {
                if libc::ioctl(fd, UI_SET_KEYBIT, code as libc::c_int) != 0 {
                    return None;
                }
            }
            let mut setup = UinputUserDev {
                name: [0; 80],
                id: [0x03, 0x1, 0x6a73, 0x1],
                ff_effects_max: 0,
                abs: [0; 256],
            };
            let name = b"mangrs-typing-test";
            setup.name[..name.len()].copy_from_slice(name);
            let bytes = std::slice::from_raw_parts(
                &setup as *const UinputUserDev as *const u8,
                std::mem::size_of::<UinputUserDev>(),
            );
            if libc::write(fd, bytes.as_ptr() as *const libc::c_void, bytes.len()) < 0 {
                return None;
            }
            if libc::ioctl(fd, UI_DEV_CREATE) != 0 {
                return None;
            }
        }
        Some(Self { file })
    }

    fn emit(&self, code: u16, value: i32) {
        let event = InputEvent {
            tv_sec: 0,
            tv_usec: 0,
            type_: EV_KEY,
            code,
            value,
        };
        let report = InputEvent {
            type_: EV_SYN,
            code: SYN_REPORT,
            value: 0,
            ..event
        };
        let fd = self.file.as_raw_fd();
        unsafe {
            for ev in [&event, &report] {
                let _ = libc::write(
                    fd,
                    ev as *const InputEvent as *const libc::c_void,
                    std::mem::size_of::<InputEvent>(),
                );
            }
        }
    }

    /// Giữ Ctrl rồi bấm một phím: Ctrl+A chọn tất, Ctrl+C copy.
    fn chord(&self, code: u16) {
        self.emit(KEY_LEFTCTRL, 1);
        std::thread::sleep(SHIFT_SETTLE);
        self.emit(code, 1);
        self.emit(code, 0);
        std::thread::sleep(SHIFT_SETTLE);
        self.emit(KEY_LEFTCTRL, 0);
    }

    fn press(&self, key: &Key) {
        if key.shift {
            self.emit(KEY_LEFTSHIFT, 1);
            std::thread::sleep(SHIFT_SETTLE);
        }
        self.emit(key.code, 1);
        self.emit(key.code, 0);
        if key.shift {
            std::thread::sleep(SHIFT_SETTLE);
            self.emit(KEY_LEFTSHIFT, 0);
        }
    }

    /// Bấm một ký tự trong chuỗi phím.
    fn type_char(&self, c: char, interval: u64) {
        match c {
            '\n' => self.press(&Key {
                code: KEY_ENTER,
                shift: false,
            }),
            '\t' => self.press(&Key {
                code: KEY_TAB,
                shift: false,
            }),
            '\u{8}' => self.press(&Key {
                code: KEY_BACKSPACE,
                shift: false,
            }),
            other => match key_for(other) {
                Some(key) => self.press(&key),
                // Chữ có dấu sẵn không gõ được bằng bàn phím thật: bỏ qua.
                None => return,
            },
        }
        std::thread::sleep(Duration::from_millis(interval));
    }

    fn type_text(&self, text: &str, interval: u64) {
        for c in text.chars() {
            self.type_char(c, interval);
        }
    }
}

fn key_for(c: char) -> Option<Key> {
    let shifted = matches!(
        c,
        'A'..='Z'
            | '!'
            | '@'
            | '#'
            | '$'
            | '%'
            | '^'
            | '&'
            | '*'
            | '('
            | ')'
            | '_'
            | '+'
            | '{'
            | '}'
            | ':'
            | '"'
            | '~'
            | '|'
            | '<'
            | '>'
            | '?'
    );
    let (code, shift) = match c {
        'a'..='z' => (alphabetic(c)?, false),
        'A'..='Z' => (alphabetic(c.to_ascii_lowercase())?, true),
        // KEY_1 là 2 và KEY_0 là 11: các chữ số không liền nhau.
        '1'..='9' => (KEY_1 + (c as u16 - '0' as u16) - 1, false),
        '0' => (11, false),
        ' ' => (KEY_SPACE, false),
        '-' => (12, false),
        '=' => (13, false),
        '[' => (26, false),
        ']' => (27, false),
        ';' => (39, false),
        '\'' => (40, false),
        '`' => (41, false),
        '\\' => (43, false),
        ',' => (51, false),
        '.' => (52, false),
        '/' => (53, false),
        // Dấu câu cần Shift dùng đúng phím không Shift của nó.
        '!' => (2, true),
        '@' => (3, true),
        '#' => (4, true),
        '$' => (5, true),
        '%' => (6, true),
        '^' => (7, true),
        '&' => (8, true),
        '*' => (9, true),
        '(' => (10, true),
        ')' => (11, true),
        '_' => (12, true),
        '+' => (13, true),
        '{' => (26, true),
        '}' => (27, true),
        ':' => (39, true),
        '"' => (40, true),
        '~' => (41, true),
        '|' => (43, true),
        '<' => (51, true),
        '>' => (52, true),
        '?' => (53, true),
        _ => return None,
    };
    Some(Key {
        code,
        shift: shifted && shift,
    })
}

fn alphabetic(c: char) -> Option<u16> {
    const CODES: [u16; 26] = [
        30, 48, 46, 32, 18, 33, 34, 35, 23, 36, 37, 38, 50, 49, 24, 25, 16, 19, 31, 20, 22, 47, 17,
        45, 21, 44,
    ];
    let idx = (c as u8).checked_sub(b'a')? as usize;
    CODES.get(idx).copied()
}

/// Chọn tất và copy chữ trong app, rồi đọc clipboard. `None` khi không đọc được
/// (app không copy gì, hoặc máy thiếu `wl-clipboard`/`xclip`).
fn copy_all(keyboard: &Keyboard) -> Option<String> {
    keyboard.chord(KEY_A);
    std::thread::sleep(Duration::from_millis(150));
    keyboard.chord(KEY_C);
    std::thread::sleep(Duration::from_millis(250));
    for (program, args) in [
        ("wl-paste", vec!["--no-newline"]),
        ("xclip", vec!["-o", "-selection", "clipboard"]),
    ] {
        if let Ok(out) = std::process::Command::new(program).args(&args).output() {
            if out.status.success() {
                if let Ok(text) = String::from_utf8(out.stdout) {
                    if !text.is_empty() {
                        return Some(text);
                    }
                }
            }
        }
    }
    None
}

/// Vị trí lệch đầu tiên và số ký tự giống nhau, xét theo ký tự (không theo byte).
fn diff_stats(want: &[char], have: &[char]) -> (usize, usize) {
    let at = want
        .iter()
        .zip(have.iter())
        .position(|(a, b)| a != b)
        .unwrap_or(want.len().min(have.len()));
    let same = want.iter().zip(have.iter()).filter(|(a, b)| a == b).count();
    (at, same)
}

/// `\n` xuống dòng, `\b` Backspace, `\t` Tab, `\\` dấu gạch chéo ngược.
fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('b') => out.push('\u{8}'),
            Some('t') => out.push('\t'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

struct Options {
    /// Mỗi phần tử là một chuỗi phím, gõ xong cách nhau một dấu cách.
    texts: Vec<String>,
    /// Các mức trễ giữa hai phím, tính bằng ms.
    speeds: Vec<u64>,
    delay: u64,
    newline: bool,
    dry_run: bool,
    no_compare: bool,
    /// Chữ mong đợi (có dấu) để kết luận đúng/sai.
    expect: Option<String>,
    /// Ghi chữ của lần chạy này làm file chuẩn cho các lần sau.
    save_expect: Option<String>,
}

fn fail(message: &str) -> ! {
    eprintln!("typing-test: {message}");
    eprintln!("xem --help");
    std::process::exit(2)
}

fn usage() -> ! {
    println!(
        "\
typing-test: gõ các chuỗi phím vào app đang focus, với tốc độ chọn được.
Không đổi mode, không sửa gì: bạn tự chọn mode trong cửa sổ cài đặt MăngRS.

  --file <đường dẫn>   mỗi dòng một chuỗi phím; dòng bắt đầu bằng # là chú thích
  --text \"<phím>\"       một chuỗi phím, lặp lại được nhiều lần
  --speed <ms>         trễ giữa hai phím (mặc định 60)
  --speeds a,b,c       nhiều mức, gõ lại toàn bộ nội dung ở từng mức
  --delay <giây>       đếm ngược trước khi gõ (mặc định 5)
  --newline            xuống dòng giữa các chuỗi (mặc định: nối bằng dấu cách)
  --dry-run            in kế hoạch rồi thoát, không gõ
  --expect <đường dẫn>  chữ mong đợi (có dấu) để kết luận ĐÚNG/SAI
  --save-expect <đường dẫn>  ghi chữ của lần chạy này làm chuẩn cho lần sau
  --no-compare         không Ctrl+A/Ctrl+C sau khi gõ xong
  --help

Trong --file/--text: \\n Enter, \\b Backspace, \\t Tab. Nội dung là PHÍM bạn bấm,
không phải chữ có dấu: muốn ra \"chào\" thì viết \"chaof\".

Ví dụ: cargo run --release -- --file cases.txt --speeds 120,60,30"
    );
    std::process::exit(0)
}

fn parse_args() -> Options {
    let mut texts: Vec<String> = Vec::new();
    let mut speeds: Vec<u64> = Vec::new();
    let mut delay = 5u64;
    let mut newline = false;
    let mut dry_run = false;
    let mut no_compare = false;
    let mut expect: Option<String> = None;
    let mut save_expect: Option<String> = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let (flag, inline) = match arg.split_once('=') {
            Some((f, v)) => (f.to_string(), Some(v.to_string())),
            None => (arg, None),
        };
        let mut value = |what: &str| -> String {
            inline.clone().unwrap_or_else(|| {
                args.next()
                    .unwrap_or_else(|| fail(&format!("{what} cần một giá trị")))
            })
        };
        match flag.as_str() {
            "--file" => {
                let path = value("--file");
                match std::fs::read_to_string(&path) {
                    Ok(text) => texts.extend(
                        text.lines()
                            .map(str::trim)
                            .filter(|line| !line.is_empty() && !line.starts_with('#'))
                            .map(unescape),
                    ),
                    Err(err) => fail(&format!("không đọc được {path}: {err}")),
                }
            }
            "--text" => texts.push(unescape(&value("--text"))),
            "--speed" => {
                let raw = value("--speed");
                match raw.parse::<u64>() {
                    Ok(ms) => speeds.push(ms),
                    Err(_) => fail("--speed cần số ms"),
                }
            }
            "--speeds" => {
                for part in value("--speeds").split(',') {
                    match part.trim().parse::<u64>() {
                        Ok(ms) => speeds.push(ms),
                        Err(_) => fail("--speeds cần danh sách ms, ví dụ 120,60,30"),
                    }
                }
            }
            "--delay" => {
                let raw = value("--delay");
                delay = raw
                    .parse::<u64>()
                    .unwrap_or_else(|_| fail("--delay cần số giây"));
            }
            "--newline" => newline = true,
            "--dry-run" => dry_run = true,
            "--no-compare" => no_compare = true,
            "--save-expect" => save_expect = Some(value("--save-expect")),
            "--expect" => {
                let path = value("--expect");
                match std::fs::read_to_string(&path) {
                    Ok(text) => expect = Some(unescape(&text)),
                    Err(err) => fail(&format!("không đọc được {path}: {err}")),
                }
            }
            "--help" | "-h" => usage(),
            other => fail(&format!("tham số lạ `{other}`")),
        }
    }
    if texts.is_empty() {
        fail("chưa có nội dung: dùng --file hoặc --text")
    }
    if speeds.is_empty() {
        speeds.push(60);
    }
    Options {
        texts,
        speeds,
        delay,
        newline,
        dry_run,
        no_compare,
        expect,
        save_expect,
    }
}

fn main() {
    let options = parse_args();
    let keys: usize = options.texts.iter().map(|t| t.chars().count()).sum();
    if options.dry_run {
        println!(
            "kế hoạch: {} chuỗi, {} phím, {} mức tốc độ = {} lượt gõ",
            options.texts.len(),
            keys,
            options.speeds.len(),
            options.texts.len() * options.speeds.len()
        );
        println!(
            "tốc độ: {} ms",
            options
                .speeds
                .iter()
                .map(|s| s.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        );
        return;
    }
    let keyboard = match Keyboard::open() {
        Some(k) => k,
        None => fail("không mở được /dev/uinput (kiểm tra quyền: ls -l /dev/uinput)"),
    };
    println!(
        "{} chuỗi, {} phím, {} mức tốc độ; gõ vào app đang focus, không đổi mode",
        options.texts.len(),
        keys,
        options.speeds.len()
    );
    println!(
        "tốc độ đã đặt: {}",
        options
            .speeds
            .iter()
            .map(|speed| format!("{speed}ms/phím"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    if options.delay > 0 {
        print!("gõ sau");
        for left in (1..=options.delay).rev() {
            print!(" {left}");
            use std::io::Write;
            let _ = std::io::stdout().flush();
            std::thread::sleep(Duration::from_secs(1));
        }
        println!(" -> chuyển sang app của bạn");
    }
    let mut expected = String::new();
    for speed in &options.speeds {
        // Chỉ phím thường, để nhãn xuống được app nguyên vẹn. Luôn có nhãn, kể
        // cả khi chỉ một mức, để phần chữ của từng mức cắt ra được.
        let marker = format!(" [[{speed}]] ");
        keyboard.type_text(&marker, *speed);
        expected.push_str(&marker);
        for (number, text) in options.texts.iter().enumerate() {
            println!("  {:>4}ms chuỗi{} {text}", speed, number + 1);
            keyboard.type_text(text, *speed);
            // Mặc định nối liền một dòng; --newline thì mỗi chuỗi một dòng.
            let last = number + 1 == options.texts.len();
            let ending = if options.newline && !last { '\n' } else { ' ' };
            keyboard.type_char(ending, 0);
            expected.push_str(text);
            expected.push(ending);
        }
    }
    println!("xong: đọc chữ trong app của bạn");
    if options.no_compare {
        return;
    }
    println!();
    let Some(got) = copy_all(&keyboard) else {
        println!(
            "không copy được chữ trong app: cần wl-clipboard (wl-paste) hoặc xclip, \
             và app phải cho Ctrl+A/Ctrl+C"
        );
        return;
    };
    let markers: Vec<String> = options
        .speeds
        .iter()
        .map(|speed| format!(" [[{speed}]] "))
        .collect();
    let segments = split_segments(&got, &markers);
    let Some((base_speed, base)) = segments.first() else {
        println!("không tìm thấy nhãn tốc độ trong chữ của app — chữ có thể đã bị đổi");
        return;
    };
    if let Some(path) = options.save_expect.as_deref() {
        let last = segments
            .last()
            .map(|(_, body)| normalize(body))
            .unwrap_or_default();
        match std::fs::write(path, &last) {
            Ok(()) => println!("đã ghi chuẩn vào {path}:"),
            Err(err) => println!("không ghi được {path}: {err}"),
        }
        println!("  {last}");
    }
    println!("so sánh: mốc {base_speed}ms là chuẩn");
    let mut wrong = 0;
    for (speed, body) in segments.iter().skip(1) {
        if normalize(body) == normalize(base) {
            println!("  {speed}ms: ĐÚNG (giống hệt mốc {base_speed}ms)");
        } else {
            wrong += 1;
            let (at, same) = diff_stats(
                &normalize(base).chars().collect::<Vec<_>>(),
                &normalize(body).chars().collect::<Vec<_>>(),
            );
            println!(
                "  {speed}ms: SAI — lệch ở ký tự {at}, {same}/{} ký tự giống",
                normalize(base).chars().count()
            );
            println!("    chuẩn: {}", context(&normalize(base), at));
            println!("    app:   {}", context(&normalize(body), at));
        }
    }
    if let Some(expected_text) = options.expect.as_deref() {
        let want = normalize(expected_text);
        let have = normalize(
            &segments
                .last()
                .map(|(_, body)| body.clone())
                .unwrap_or_default(),
        );
        let (at, same) = diff_stats(
            &want.chars().collect::<Vec<_>>(),
            &have.chars().collect::<Vec<_>>(),
        );
        if want == have {
            println!("  so với chữ mong đợi: ĐÚNG");
        } else {
            wrong += 1;
            println!(
                "  so với chữ mong đợi: SAI — lệch ở ký tự {at}, {same}/{} ký tự giống",
                want.chars().count()
            );
            println!("    mong đợi: {}", context(&want, at));
            println!("    app:      {}", context(&have, at));
        }
    } else if segments.len() == 1 {
        println!(
            "  chỉ có một mức tốc độ và không có --expect: chưa có gì để so. \
             Thêm mức thứ hai (--speeds 120,20) hoặc --expect <file>"
        );
    }
    if wrong == 0 && (segments.len() > 1 || options.expect.is_some()) {
        println!("kết luận: ĐÚNG");
    } else if wrong > 0 {
        println!("kết luận: SAI ({wrong} chỗ)");
    }
}

/// Gom chữ của app thành từng đoạn theo nhãn tốc độ, bỏ nhãn.
fn split_segments(text: &str, markers: &[String]) -> Vec<(u64, String)> {
    let mut out: Vec<(u64, String)> = Vec::new();
    let mut rest = text;
    for marker in markers {
        let Some(at) = rest.find(marker.as_str()) else {
            continue;
        };
        let body_start = at + marker.len();
        let body = &rest[body_start..];
        let end = markers
            .iter()
            .filter_map(|next| body.find(next.as_str()))
            .min()
            .unwrap_or(body.len());
        let speed = marker
            .trim()
            .trim_start_matches("[[")
            .trim_end_matches("]]")
            .parse::<u64>()
            .unwrap_or(0);
        out.push((speed, body[..end].to_string()));
        rest = body;
    }
    out
}

/// Bỏ khoảng trắng thừa hai đầu và gộp mọi khoảng trắng ở giữa thành một, để
/// so chữ mà không bị nhiễu bởi dấu cách cuối dòng.
fn normalize(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Đoạn chữ quanh vị trí lệch, để nhìn thấy ngay sai ở đâu.
fn context(text: &str, at: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    let from = at.saturating_sub(20);
    chars.iter().skip(from).take(48).collect::<String>()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chars(text: &str) -> Vec<char> {
        text.chars().collect()
    }

    #[test]
    fn an_identical_text_has_no_difference() {
        let (at, same) = diff_stats(&chars("xin chao"), &chars("xin chao"));
        assert_eq!((at, same), (8, 8));
    }

    #[test]
    fn a_conversion_differs_where_the_engine_changed_the_keys() {
        // "chaof" gõ ra "chào": lệch ở vị trí 3, các ký tự trước vẫn giống.
        let (at, same) = diff_stats(&chars("chaof"), &chars("chào"));
        assert_eq!(at, 2, "c,h giống, tới 'a' thì engine đã đổi thành 'à'");
        assert_eq!(same, 3, "c, h và 'o' cuối vẫn trùng vị trí");
    }

    #[test]
    fn a_lost_character_shows_where_it_went_missing() {
        let (at, same) = diff_stats(&chars("tieengs"), &chars("tiengs"));
        assert_eq!(at, 3, "hai chữ 'e' đầu trùng, tới vị trí 3 mới lệch");
        assert_eq!(same, 3);
    }
}

#[cfg(test)]
mod segment_tests {
    use super::*;

    #[test]
    fn segments_are_cut_at_their_own_marker() {
        let markers = vec![" [[120]] ".to_string(), " [[20]] ".to_string()];
        let typed = " [[120]] xin chào  [[20]] xin hào ";
        let segments = split_segments(typed, &markers);
        assert_eq!(segments.len(), 2);
        assert_eq!(segments[0].0, 120);
        assert_eq!(normalize(&segments[0].1), "xin chào");
        assert_eq!(segments[1].0, 20);
        assert_eq!(normalize(&segments[1].1), "xin hào");
    }

    #[test]
    fn a_marker_lost_in_transit_only_drops_that_segment() {
        let markers = vec![" [[120]] ".to_string(), " [[20]] ".to_string()];
        let typed = " [[120]] xin chào   xin chào ";
        let segments = split_segments(typed, &markers);
        assert_eq!(segments.len(), 1, "mất nhãn thì bỏ mức đó, không báo sai");
    }

    #[test]
    fn normalize_ignores_trailing_and_repeated_spaces() {
        assert_eq!(normalize("  xin   chào  "), "xin chào");
    }
}
