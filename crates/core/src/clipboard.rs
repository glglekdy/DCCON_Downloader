//! 디시콘·아카콘 이미지를 시스템 클립보드에 복사한다.
//!
//! - 정적 이미지(PNG/JPG/WebP/1프레임 GIF): 이미지 데이터(Windows: `PNG` + `CF_DIBV5` + `CF_DIB`)로
//!   넣어 메신저·브라우저·그림판·문서 편집기 어디에나 투명도 포함 그대로 붙여넣을 수 있다.
//! - 움직이는 GIF·WebP·영상(MP4/WebM): 애니메이션이 깨지지 않도록 캐시 파일 경로를
//!   파일 복사 형식(Windows: `CF_HDROP`, macOS: `POSIX file`)으로 넣는다.

use std::io::Cursor;
use std::path::{Path, PathBuf};

use image::codecs::png::PngEncoder;
use image::{ColorType, ImageEncoder, RgbaImage};
use serde::Serialize;
use sha1::{Digest, Sha1};

use crate::error::{Error, Result};
use crate::naming::{safe_ext, sanitize};

const MAX_CLIPBOARD_FILES: usize = 20;

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CopyKind {
    /// 정적 이미지(비트맵/PNG).
    Image,
    /// 움직이는 움짤·영상 파일.
    File,
}

/// 실제 바이트 헤더를 보고 확장자를 판별한다. 알 수 없으면 `fallback_ext` 를 안전하게 정리해 쓴다.
pub fn detect_ext(data: &[u8], fallback_ext: &str) -> String {
    if data.len() >= 6 && (data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a")) {
        return "gif".into();
    }
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        return "png".into();
    }
    if data.len() >= 3 && data[0] == 0xFF && data[1] == 0xD8 && data[2] == 0xFF {
        return "jpg".into();
    }
    if data.len() >= 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        return "webp".into();
    }
    if data.len() >= 8 && &data[4..8] == b"ftyp" {
        return "mp4".into();
    }
    if data.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
        return "webm".into();
    }
    safe_ext(fallback_ext, "png")
}

/// GIF 바이트에 2개 이상의 이미지 프레임이 있는지 검사한다.
pub fn is_animated_gif(data: &[u8]) -> bool {
    if data.len() < 13 || !(data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a")) {
        return false;
    }
    let mut pos: usize = 13;
    let packed = data[10];
    if (packed & 0x80) != 0 {
        let gct_size = 3usize << ((packed & 0x07) + 1);
        pos = pos.saturating_add(gct_size);
    }
    let mut frames = 0u32;
    while pos < data.len() {
        match data[pos] {
            0x3B => break, // Trailer
            0x21 => {
                // Extension block: introducer(1) + label(1) + sub-blocks
                pos = pos.saturating_add(2);
                pos = skip_gif_subblocks(data, pos);
            }
            0x2C => {
                // Image Descriptor: 10 bytes
                frames += 1;
                if frames >= 2 {
                    return true;
                }
                if pos + 10 > data.len() {
                    break;
                }
                let local_packed = data[pos + 9];
                pos += 10;
                if (local_packed & 0x80) != 0 {
                    let lct_size = 3usize << ((local_packed & 0x07) + 1);
                    pos = pos.saturating_add(lct_size);
                }
                // LZW minimum code size (1 byte) + image data sub-blocks
                pos = pos.saturating_add(1);
                pos = skip_gif_subblocks(data, pos);
            }
            _ => break,
        }
    }
    false
}

fn skip_gif_subblocks(data: &[u8], mut pos: usize) -> usize {
    while pos < data.len() {
        let len = data[pos] as usize;
        pos += 1;
        if len == 0 {
            return pos;
        }
        pos = pos.saturating_add(len);
    }
    data.len()
}

/// WebP 바이트가 애니메이션인지 검사한다 (`VP8X` 애니메이션 플래그 또는 `ANIM` 청크).
pub fn is_animated_webp(data: &[u8]) -> bool {
    if data.len() < 12 || &data[0..4] != b"RIFF" || &data[8..12] != b"WEBP" {
        return false;
    }
    let mut pos = 12;
    while pos + 8 <= data.len() {
        let fourcc = &data[pos..pos + 4];
        let size = u32::from_le_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]])
            as usize;
        let payload = pos + 8;
        if fourcc == b"ANIM" {
            return true;
        }
        if fourcc == b"VP8X" && payload < data.len() && (data[payload] & 0x02) != 0 {
            return true;
        }
        let padded = size.saturating_add(size & 1);
        pos = payload.saturating_add(padded);
    }
    false
}

fn is_video(data: &[u8], ext: &str) -> bool {
    matches!(ext, "mp4" | "webm")
        || (data.len() >= 8 && &data[4..8] == b"ftyp")
        || data.starts_with(&[0x1A, 0x45, 0xDF, 0xA3])
}

/// `CF_DIBV5` 버퍼: 124바이트 `BITMAPV5HEADER` + 아래→위 32비트 BGRA 픽셀.
pub fn build_dibv5(img: &RgbaImage) -> Vec<u8> {
    let (w, h) = img.dimensions();
    let pixel_bytes = (w as usize) * (h as usize) * 4;
    let mut out = Vec::with_capacity(124 + pixel_bytes);

    out.extend_from_slice(&124u32.to_le_bytes()); // bV5Size
    out.extend_from_slice(&(w as i32).to_le_bytes()); // bV5Width
    out.extend_from_slice(&(h as i32).to_le_bytes()); // bV5Height (양수 = 아래→위)
    out.extend_from_slice(&1u16.to_le_bytes()); // bV5Planes
    out.extend_from_slice(&32u16.to_le_bytes()); // bV5BitCount
    out.extend_from_slice(&3u32.to_le_bytes()); // bV5Compression = BI_BITFIELDS
    out.extend_from_slice(&(pixel_bytes as u32).to_le_bytes()); // bV5SizeImage
    out.extend_from_slice(&0i32.to_le_bytes()); // bV5XPelsPerMeter
    out.extend_from_slice(&0i32.to_le_bytes()); // bV5YPelsPerMeter
    out.extend_from_slice(&0u32.to_le_bytes()); // bV5ClrUsed
    out.extend_from_slice(&0u32.to_le_bytes()); // bV5ClrImportant
    out.extend_from_slice(&0x00FF_0000u32.to_le_bytes()); // bV5RedMask
    out.extend_from_slice(&0x0000_FF00u32.to_le_bytes()); // bV5GreenMask
    out.extend_from_slice(&0x0000_00FFu32.to_le_bytes()); // bV5BlueMask
    out.extend_from_slice(&0xFF00_0000u32.to_le_bytes()); // bV5AlphaMask
    out.extend_from_slice(&0x7352_4742u32.to_le_bytes()); // bV5CSType = LCS_sRGB ('sRGB')
    out.extend_from_slice(&[0u8; 36]); // bV5Endpoints
    out.extend_from_slice(&0u32.to_le_bytes()); // bV5GammaRed
    out.extend_from_slice(&0u32.to_le_bytes()); // bV5GammaGreen
    out.extend_from_slice(&0u32.to_le_bytes()); // bV5GammaBlue
    out.extend_from_slice(&4u32.to_le_bytes()); // bV5Intent = LCS_GM_IMAGES
    out.extend_from_slice(&0u32.to_le_bytes()); // bV5ProfileData
    out.extend_from_slice(&0u32.to_le_bytes()); // bV5ProfileSize
    out.extend_from_slice(&0u32.to_le_bytes()); // bV5Reserved
    debug_assert_eq!(out.len(), 124);

    for y in (0..h).rev() {
        for x in 0..w {
            let [r, g, b, a] = img.get_pixel(x, y).0;
            out.extend_from_slice(&[b, g, r, a]);
        }
    }
    out
}

/// `CF_DIB` 버퍼: 40바이트 `BITMAPINFOHEADER` + 흰 배경에 합성한 아래→위 32비트 BGRX 픽셀.
/// 투명도를 무시하는 구형 앱(그림판 등)에서도 검은 배경이 나오지 않게 흰색에 합성한다.
pub fn build_dib(img: &RgbaImage) -> Vec<u8> {
    let (w, h) = img.dimensions();
    let pixel_bytes = (w as usize) * (h as usize) * 4;
    let mut out = Vec::with_capacity(40 + pixel_bytes);

    out.extend_from_slice(&40u32.to_le_bytes()); // biSize
    out.extend_from_slice(&(w as i32).to_le_bytes()); // biWidth
    out.extend_from_slice(&(h as i32).to_le_bytes()); // biHeight (양수 = 아래→위)
    out.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
    out.extend_from_slice(&32u16.to_le_bytes()); // biBitCount
    out.extend_from_slice(&0u32.to_le_bytes()); // biCompression = BI_RGB
    out.extend_from_slice(&(pixel_bytes as u32).to_le_bytes()); // biSizeImage
    out.extend_from_slice(&0i32.to_le_bytes()); // biXPelsPerMeter
    out.extend_from_slice(&0i32.to_le_bytes()); // biYPelsPerMeter
    out.extend_from_slice(&0u32.to_le_bytes()); // biClrUsed
    out.extend_from_slice(&0u32.to_le_bytes()); // biClrImportant
    debug_assert_eq!(out.len(), 40);

    for y in (0..h).rev() {
        for x in 0..w {
            let [r, g, b, a] = img.get_pixel(x, y).0;
            let a = a as u16;
            let inv = 255 - a;
            let cr = ((r as u16 * a + 255 * inv + 127) / 255) as u8;
            let cg = ((g as u16 * a + 255 * inv + 127) / 255) as u8;
            let cb = ((b as u16 * a + 255 * inv + 127) / 255) as u8;
            out.extend_from_slice(&[cb, cg, cr, 0xFF]);
        }
    }
    out
}

fn encode_png(raw: &[u8], img: &RgbaImage) -> Result<Vec<u8>> {
    if raw.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Ok(raw.to_vec());
    }
    let mut buf = Vec::new();
    let encoder = PngEncoder::new(Cursor::new(&mut buf));
    encoder
        .write_image(img.as_raw(), img.width(), img.height(), ColorType::Rgba8.into())
        .map_err(|e| Error::Parse(format!("PNG 변환 실패: {e}")))?;
    Ok(buf)
}

/// `\\?\` 확장 경로 접두사를 벗긴다 (Electron/Chromium/카카오톡 등이 `CF_HDROP` 에서 거부하는 경우가 있다).
pub fn strip_verbatim_prefix(path: &Path) -> String {
    let s = path.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        s.into_owned()
    }
}

/// Windows `CF_HDROP` (`DROPFILES` + UTF-16LE 이중 NULL 종료 경로).
pub fn build_dropfiles(path: &Path) -> Vec<u8> {
    let clean = strip_verbatim_prefix(path);
    let wide: Vec<u16> = clean.encode_utf16().collect();
    let mut out = Vec::with_capacity(20 + (wide.len() + 2) * 2);
    out.extend_from_slice(&20u32.to_le_bytes()); // pFiles
    out.extend_from_slice(&0i32.to_le_bytes()); // pt.x
    out.extend_from_slice(&0i32.to_le_bytes()); // pt.y
    out.extend_from_slice(&0u32.to_le_bytes()); // fNC = FALSE
    out.extend_from_slice(&1u32.to_le_bytes()); // fWide = TRUE
    for u in wide {
        out.extend_from_slice(&u.to_le_bytes());
    }
    out.extend_from_slice(&0u16.to_le_bytes()); // 경로 끝
    out.extend_from_slice(&0u16.to_le_bytes()); // 목록 끝
    out
}

/// 클립보드 파일 복사용 임시 파일을 `dir` 에 저장하고 절대 경로를 돌려준다.
pub fn stage_clipboard_file(dir: &Path, data: &[u8], ext: &str, name: &str) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    prune_clipboard_dir(dir, MAX_CLIPBOARD_FILES);

    let ext = safe_ext(ext, "png");
    let stem = sanitize(name, "dccon");
    let primary = dir.join(format!("{stem}.{ext}"));

    let written = match write_atomic(&primary, data) {
        Ok(()) => primary,
        Err(_) => {
            // 다른 앱이 같은 이름의 이전 파일을 잠그고 있으면 해시를 붙여 쓴다.
            let hash = hex::encode(&Sha1::digest(data)[..4]);
            let fallback = dir.join(format!("{stem}_{hash}.{ext}"));
            write_atomic(&fallback, data)?;
            fallback
        }
    };
    let abs = std::fs::canonicalize(&written).unwrap_or(written);
    Ok(PathBuf::from(strip_verbatim_prefix(&abs)))
}

fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, data)?;
    match std::fs::rename(&tmp, path) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}

fn prune_clipboard_dir(dir: &Path, keep: usize) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(PathBuf, std::time::SystemTime)> = rd
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if !p.is_file() {
                return None;
            }
            let modified = e.metadata().ok()?.modified().ok()?;
            Some((p, modified))
        })
        .collect();
    if files.len() < keep {
        return;
    }
    files.sort_by_key(|(_, t)| *t);
    let drop_count = files.len().saturating_sub(keep - 1);
    for (p, _) in files.into_iter().take(drop_count) {
        let _ = std::fs::remove_file(p);
    }
}

/// 미디어를 시스템 클립보드에 복사한다.
pub fn copy_media(data: &[u8], ext: &str, name: &str, clipboard_dir: &Path) -> Result<CopyKind> {
    if data.is_empty() {
        return Err(Error::Parse("비어 있는 이미지입니다.".into()));
    }
    let real_ext = detect_ext(data, ext);
    let as_file = is_video(data, &real_ext) || is_animated_gif(data) || is_animated_webp(data);

    if as_file {
        let staged = stage_clipboard_file(clipboard_dir, data, &real_ext, name)?;
        platform::copy_file(&staged)?;
        return Ok(CopyKind::File);
    }

    let img = image::load_from_memory(data)
        .map_err(|e| Error::Parse(format!("이미지를 해석하지 못했습니다: {e}")))?
        .to_rgba8();
    let png = encode_png(data, &img)?;
    platform::copy_image(&png, &img, clipboard_dir, name)?;
    Ok(CopyKind::Image)
}

#[cfg(windows)]
mod platform {
    use std::path::Path;
    use std::ptr::null_mut;
    use std::time::Duration;

    use image::RgbaImage;
    use windows_sys::Win32::Foundation::{GlobalFree, HANDLE};
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{
        GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE,
    };
    use windows_sys::Win32::System::Ole::{CF_DIB, CF_DIBV5, CF_HDROP};

    use super::{build_dib, build_dibv5, build_dropfiles};
    use crate::error::{Error, Result};

    struct ClipboardGuard;

    impl ClipboardGuard {
        fn open() -> Result<Self> {
            for attempt in 0..10 {
                // SAFETY: NULL HWND 는 현재 작업에 클립보드를 연결한다.
                if unsafe { OpenClipboard(null_mut()) } != 0 {
                    return Ok(Self);
                }
                if attempt < 9 {
                    std::thread::sleep(Duration::from_millis(15));
                }
            }
            Err(Error::Io(std::io::Error::last_os_error()))
        }
    }

    impl Drop for ClipboardGuard {
        fn drop(&mut self) {
            // SAFETY: open() 이 성공한 경우에만 생성된다.
            unsafe {
                CloseClipboard();
            }
        }
    }

    fn register_format(name: &str) -> Result<u32> {
        let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: NULL 종료된 UTF-16 문자열 포인터.
        let id = unsafe { RegisterClipboardFormatW(wide.as_ptr()) };
        if id == 0 {
            Err(Error::Io(std::io::Error::last_os_error()))
        } else {
            Ok(id)
        }
    }

    fn set_bytes(format: u32, bytes: &[u8]) -> Result<()> {
        // SAFETY: Win32 GlobalAlloc/GlobalLock/SetClipboardData 표준 호출.
        unsafe {
            let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
            if hmem.is_null() {
                return Err(Error::Io(std::io::Error::last_os_error()));
            }
            let ptr = GlobalLock(hmem);
            if ptr.is_null() {
                GlobalFree(hmem);
                return Err(Error::Io(std::io::Error::last_os_error()));
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr as *mut u8, bytes.len());
            GlobalUnlock(hmem);
            if SetClipboardData(format, hmem as HANDLE).is_null() {
                let err = std::io::Error::last_os_error();
                GlobalFree(hmem);
                return Err(Error::Io(err));
            }
            Ok(())
        }
    }

    pub fn copy_image(
        png: &[u8],
        img: &RgbaImage,
        _clipboard_dir: &Path,
        _name: &str,
    ) -> Result<()> {
        let dibv5 = build_dibv5(img);
        let dib = build_dib(img);
        let png_fmt = register_format("PNG")?;

        let _guard = ClipboardGuard::open()?;
        // SAFETY: 클립보드가 열려 있다.
        if unsafe { EmptyClipboard() } == 0 {
            return Err(Error::Io(std::io::Error::last_os_error()));
        }
        set_bytes(png_fmt, png)?;
        set_bytes(CF_DIBV5 as u32, &dibv5)?;
        set_bytes(CF_DIB as u32, &dib)?;
        Ok(())
    }

    pub fn copy_file(path: &Path) -> Result<()> {
        let dropfiles = build_dropfiles(path);
        let drop_effect_fmt = register_format("Preferred DropEffect")?;
        let copy_effect = 1u32.to_le_bytes(); // DROPEFFECT_COPY

        let _guard = ClipboardGuard::open()?;
        // SAFETY: 클립보드가 열려 있다.
        if unsafe { EmptyClipboard() } == 0 {
            return Err(Error::Io(std::io::Error::last_os_error()));
        }
        set_bytes(CF_HDROP as u32, &dropfiles)?;
        set_bytes(drop_effect_fmt, &copy_effect)?;
        Ok(())
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use std::path::Path;
    use std::process::Command;

    use image::RgbaImage;

    use super::stage_clipboard_file;
    use crate::error::{Error, Result};

    fn run_osascript(script: &str, path: &Path) -> Result<()> {
        let status = Command::new("osascript")
            .arg("-e")
            .arg("on run argv")
            .arg("-e")
            .arg(script)
            .arg("-e")
            .arg("end run")
            .arg("--")
            .arg(path)
            .status()
            .map_err(Error::Io)?;
        if status.success() {
            Ok(())
        } else {
            Err(Error::Io(std::io::Error::other("클립보드 복사 실패")))
        }
    }

    pub fn copy_image(
        png: &[u8],
        _img: &RgbaImage,
        clipboard_dir: &Path,
        name: &str,
    ) -> Result<()> {
        let staged = stage_clipboard_file(clipboard_dir, png, "png", name)?;
        run_osascript(
            "set the clipboard to (read (POSIX file (item 1 of argv)) as «class PNGf»)",
            &staged,
        )
    }

    pub fn copy_file(path: &Path) -> Result<()> {
        run_osascript("set the clipboard to (POSIX file (item 1 of argv))", path)
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod platform {
    use std::path::Path;

    use image::RgbaImage;

    use crate::error::{Error, Result};

    pub fn copy_image(
        _png: &[u8],
        _img: &RgbaImage,
        _clipboard_dir: &Path,
        _name: &str,
    ) -> Result<()> {
        Err(Error::Io(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "이 운영체제에서는 클립보드 복사를 지원하지 않습니다.",
        )))
    }

    pub fn copy_file(_path: &Path) -> Result<()> {
        Err(Error::Io(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "이 운영체제에서는 클립보드 복사를 지원하지 않습니다.",
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn minimal_gif(frames: usize) -> Vec<u8> {
        let mut g = Vec::new();
        g.extend_from_slice(b"GIF89a");
        // Logical Screen Descriptor: 1x1, no GCT
        g.extend_from_slice(&[1, 0, 1, 0, 0x00, 0, 0]);
        for _ in 0..frames {
            // Graphics Control Extension (optional)
            g.extend_from_slice(&[0x21, 0xF9, 0x04, 0x00, 0x0A, 0x00, 0x00, 0x00]);
            // Image Descriptor: 1x1 at (0,0), no LCT
            g.extend_from_slice(&[0x2C, 0, 0, 0, 0, 1, 0, 1, 0, 0x00]);
            // LZW min code size = 2, 1 sub-block of 2 bytes, terminator
            g.extend_from_slice(&[0x02, 0x02, 0x4C, 0x01, 0x00]);
        }
        g.push(0x3B);
        g
    }

    #[test]
    fn animated_gif_detection() {
        assert!(!is_animated_gif(&minimal_gif(1)));
        assert!(is_animated_gif(&minimal_gif(2)));
        assert!(!is_animated_gif(b"not a gif"));
        assert!(!is_animated_gif(b"GIF89a")); // truncated
    }

    #[test]
    fn animated_webp_detection() {
        // VP8X with animation flag (bit 1 = 0x02)
        let mut anim = Vec::new();
        anim.extend_from_slice(b"RIFF");
        anim.extend_from_slice(&22u32.to_le_bytes());
        anim.extend_from_slice(b"WEBP");
        anim.extend_from_slice(b"VP8X");
        anim.extend_from_slice(&10u32.to_le_bytes());
        anim.extend_from_slice(&[0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert!(is_animated_webp(&anim));

        // Static VP8X (bit 1 = 0)
        anim[20] = 0x00;
        assert!(!is_animated_webp(&anim));
    }

    #[test]
    fn detect_ext_from_magic() {
        assert_eq!(detect_ext(b"GIF89a...", "png"), "gif");
        assert_eq!(detect_ext(b"\x89PNG\r\n\x1a\n...", "jpg"), "png");
        assert_eq!(detect_ext(&[0xFF, 0xD8, 0xFF, 0xE0], "png"), "jpg");
        assert_eq!(detect_ext(b"RIFF1234WEBP", "png"), "webp");
        assert_eq!(detect_ext(b"\x00\x00\x00\x18ftypmp42", "png"), "mp4");
        assert_eq!(detect_ext(b"unknown", "PNG"), "png");
    }

    #[test]
    fn dib_and_dibv5_layout() {
        let mut img = RgbaImage::new(2, 2);
        // top-left: red opaque, bottom-right: blue 50% transparent
        img.put_pixel(0, 0, image::Rgba([255, 0, 0, 255]));
        img.put_pixel(1, 0, image::Rgba([0, 255, 0, 255]));
        img.put_pixel(0, 1, image::Rgba([0, 0, 0, 0]));
        img.put_pixel(1, 1, image::Rgba([0, 0, 255, 128]));

        let v5 = build_dibv5(&img);
        assert_eq!(v5.len(), 124 + 16);
        assert_eq!(u32::from_le_bytes(v5[0..4].try_into().unwrap()), 124);
        // Bottom row comes first (y=1): (0,1) transparent, (1,1) blue 50%
        assert_eq!(&v5[124..128], &[0, 0, 0, 0]);
        assert_eq!(&v5[128..132], &[255, 0, 0, 128]);
        // Top row comes second (y=0): (0,0) red -> BGRA [0, 0, 255, 255]
        assert_eq!(&v5[132..136], &[0, 0, 255, 255]);

        let dib = build_dib(&img);
        assert_eq!(dib.len(), 40 + 16);
        assert_eq!(u32::from_le_bytes(dib[0..4].try_into().unwrap()), 40);
        // Transparent pixel (0,1) blended over white -> [255, 255, 255, 255]
        assert_eq!(&dib[40..44], &[255, 255, 255, 255]);
        // Top-left red pixel (0,0) -> BGRX [0, 0, 255, 255]
        assert_eq!(&dib[48..52], &[0, 0, 255, 255]);
    }

    #[test]
    fn dropfiles_utf16_double_null() {
        let p = Path::new(r"\\?\C:\temp\안녕.gif");
        let buf = build_dropfiles(p);
        assert_eq!(u32::from_le_bytes(buf[0..4].try_into().unwrap()), 20);
        assert_eq!(u32::from_le_bytes(buf[16..20].try_into().unwrap()), 1);
        let units: Vec<u16> = buf[20..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        assert_eq!(units[units.len() - 2..], [0, 0]);
        let decoded = String::from_utf16(&units[..units.len() - 2]).unwrap();
        assert_eq!(decoded, r"C:\temp\안녕.gif");
    }

    #[test]
    fn stage_clipboard_file_sanitizes_and_prunes() {
        let dir = tempfile::tempdir().unwrap();
        let path = stage_clipboard_file(dir.path(), b"GIF89a", "gif", "a/b:c*d?").unwrap();
        assert!(path.exists());
        assert_eq!(path.file_name().unwrap().to_string_lossy(), "a_b_c_d_.gif");
        assert!(!path.to_string_lossy().starts_with(r"\\?\"));
    }
}
