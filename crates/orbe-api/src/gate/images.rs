//! Product image optimization via ImageMagick (`magick`).
//!
//! Validates the source is a real image, then produces:
//! - `thumb_webp`: ≤160 px, small inline thumbnail for lists.
//! - `xl_jpeg`: ≤1600 px, optimized to **≤ 1 MB** for immediate zoom.
//! - `original`: the source bytes preserved separately and served only when
//!   the user zooms further.
//!   All work happens in a temp dir cleaned up after each call.

use std::path::PathBuf;
use std::process::Command;

use crate::core::new_id;

pub const MAX_SOURCE_BYTES: usize = 25 * 1024 * 1024;
pub const MAX_XL_BYTES: usize = 1024 * 1024;
const XL_QUALITIES: [u32; 4] = [85, 75, 65, 55];

#[derive(Clone, Debug)]
pub struct ProcessedImage {
    pub thumb_webp: Vec<u8>,
    pub xl_jpeg: Vec<u8>,
    pub original: Vec<u8>,
    pub mime_original: String,
    pub thumb_bytes: usize,
    pub xl_bytes: usize,
    pub original_bytes: usize,
}

fn magick_cmd() -> &'static str {
    "magick"
}

fn run(args: &[String]) -> Result<(), String> {
    let out = Command::new(magick_cmd())
        .args(args)
        .output()
        .map_err(|e| format!("magick not available: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "magick failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(())
}

/// Process raw image bytes. Blocking (call from `spawn_blocking`).
pub fn process_blocking(bytes: &[u8], mime: &str) -> Result<ProcessedImage, String> {
    if bytes.is_empty() {
        return Err("empty image".into());
    }
    if bytes.len() > MAX_SOURCE_BYTES {
        return Err(format!(
            "image too large: {} bytes (max {MAX_SOURCE_BYTES})",
            bytes.len()
        ));
    }
    let dir: PathBuf = std::env::temp_dir().join(new_id("img"));
    std::fs::create_dir_all(&dir).map_err(|e| format!("temp dir: {e}"))?;
    let input = dir.join("in.img");
    let thumb_path = dir.join("thumb.webp");
    let xl_path = dir.join("xl.jpg");
    let result = (|| -> Result<ProcessedImage, String> {
        std::fs::write(&input, bytes).map_err(|e| format!("write: {e}"))?;
        let inp = input.to_string_lossy().to_string();
        let thumb = thumb_path.to_string_lossy().to_string();
        let xl = xl_path.to_string_lossy().to_string();

        // Thumbnail: 160 px, webp.
        run(&[
            inp.clone(),
            "-auto-orient".into(),
            "-thumbnail".into(),
            "160x160>".into(),
            "-strip".into(),
            "-quality".into(),
            "78".into(),
            format!("webp:{thumb}"),
        ])
        .map_err(|_| "not a valid image".to_string())?;
        let thumb_bytes = std::fs::read(&thumb_path)
            .map_err(|e| format!("read thumb: {e}"))?
            .len();

        // XL: ≤1600 px jpeg, shrink quality (and size) until ≤1 MB.
        let mut xl_bytes: Vec<u8>;
        let mut size = "1600x1600>".to_string();
        let mut done = false;
        for attempt in 0..6 {
            let q = XL_QUALITIES[attempt.min(XL_QUALITIES.len() - 1)];
            if attempt >= XL_QUALITIES.len() {
                size = "1200x1200>".to_string();
            }
            run(&[
                inp.clone(),
                "-auto-orient".into(),
                "-resize".into(),
                size.clone(),
                "-strip".into(),
                "-quality".into(),
                q.to_string(),
                format!("jpeg:{xl}"),
            ])?;
            xl_bytes = std::fs::read(&xl_path).map_err(|e| format!("read xl: {e}"))?;
            if xl_bytes.len() <= MAX_XL_BYTES {
                done = true;
                break;
            }
        }
        if !done {
            return Err("could not optimize image under 1 MB".into());
        }
        xl_bytes = std::fs::read(&xl_path).map_err(|e| format!("read xl: {e}"))?;

        Ok(ProcessedImage {
            thumb_webp: std::fs::read(&thumb_path).map_err(|e| format!("read thumb: {e}"))?,
            xl_jpeg: xl_bytes.clone(),
            original: bytes.to_vec(),
            mime_original: mime.to_string(),
            thumb_bytes,
            xl_bytes: xl_bytes.len(),
            original_bytes: bytes.len(),
        })
    })();
    let _ = std::fs::remove_dir_all(&dir);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_and_bad_input() {
        assert!(process_blocking(&[], "image/png").is_err());
        // Random bytes are not an image when magick is installed.
        if Command::new("magick").arg("-version").output().is_ok() {
            let res = process_blocking(b"definitely not an image", "image/png");
            assert!(res.is_err());
        }
    }

    #[test]
    fn processes_a_generated_png_into_thumb_and_xl_under_one_mb() {
        if Command::new("magick").arg("-version").output().is_err() {
            return; // CI without ImageMagick
        }
        let dir = std::env::temp_dir().join(new_id("imgtest"));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("src.png");
        let status = Command::new("magick")
            .args([
                "-size",
                "900x700",
                "gradient:purple-black",
                &src.to_string_lossy(),
            ])
            .status()
            .unwrap();
        assert!(status.success());
        let bytes = std::fs::read(&src).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        let out = process_blocking(&bytes, "image/png").unwrap();
        assert!(out.thumb_bytes > 0 && out.thumb_bytes < 120_000);
        assert!(out.xl_bytes > 0 && out.xl_bytes <= MAX_XL_BYTES);
        assert_eq!(out.original_bytes, bytes.len());
        assert_eq!(out.mime_original, "image/png");
    }
}
