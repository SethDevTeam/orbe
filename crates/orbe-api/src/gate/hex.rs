//! Hex local dictation bridge (https://github.com/anomalyco/hex).
//!
//! Uses `hex transcribe <file> --json` — Hex runs fully on-device with its
//! downloaded speech model (Whisper/Parakeet/Qwen3-ASR). No audio leaves the
//! machine. Binary and optional language come from env:
//! - `ORBE_HEX_BIN` (default `hex`)
//! - `ORBE_HEX_LANGUAGE` (optional, e.g. `es`; unset = Hex's selected language)

use std::path::PathBuf;
use std::time::Duration;

use crate::core::new_id;

pub const HEX_BIN_ENV: &str = "ORBE_HEX_BIN";
pub const HEX_LANG_ENV: &str = "ORBE_HEX_LANGUAGE";

#[derive(Clone, Debug)]
pub struct HexTranscriber {
    bin: String,
    language: Option<String>,
}

impl HexTranscriber {
    pub fn from_env() -> Self {
        Self {
            bin: std::env::var(HEX_BIN_ENV).unwrap_or_else(|_| "hex".into()),
            language: std::env::var(HEX_LANG_ENV)
                .ok()
                .filter(|l| !l.trim().is_empty()),
        }
    }

    pub fn bin(&self) -> &str {
        &self.bin
    }

    /// Transcribe raw audio bytes (webm/opus, wav, ogg, mp3, mp4…). Progress
    /// and errors never include the audio path beyond the temp filename.
    pub async fn transcribe(&self, bytes: &[u8], ext: &str) -> Result<String, String> {
        if bytes.is_empty() {
            return Err("empty audio".into());
        }
        let ext = match ext {
            "webm" | "wav" | "ogg" | "mp3" | "m4a" | "mp4" | "flac" | "aiff" | "caf" => ext,
            _ => "webm",
        };
        let path: PathBuf = std::env::temp_dir().join(format!("orbe-hex-{}.{ext}", new_id("rec")));
        tokio::fs::write(&path, bytes)
            .await
            .map_err(|e| format!("temp audio: {e}"))?;

        let mut cmd = tokio::process::Command::new(&self.bin);
        cmd.arg("transcribe").arg(&path).arg("--json");
        if let Some(lang) = &self.language {
            cmd.arg("--language").arg(lang);
        }
        let output = tokio::time::timeout(Duration::from_secs(90), cmd.output()).await;
        let _ = tokio::fs::remove_file(&path).await;

        let output = match output {
            Ok(Ok(o)) => o,
            Ok(Err(e)) => return Err(format!("hex not available: {e}")),
            Err(_) => return Err("hex timed out".into()),
        };
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        if !output.status.success() {
            let msg = if stderr.trim().is_empty() {
                stdout.trim().to_string()
            } else {
                stderr.trim().to_string()
            };
            return Err(format!("hex failed: {msg}"));
        }
        // `--json` reply: {"status":"transcript","transcript":"…"} (or plain).
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(stdout.trim()) {
            if let Some(t) = v.get("transcript").and_then(|t| t.as_str()) {
                return Ok(t.trim().to_string());
            }
        }
        Ok(stdout.trim().to_string())
    }
}

/// Content-Type → temp file extension accepted by Hex.
pub fn ext_from_content_type(ct: Option<&str>) -> &'static str {
    let ct = ct.unwrap_or("").to_lowercase();
    if ct.starts_with("audio/wav") || ct.starts_with("audio/x-wav") {
        "wav"
    } else if ct.starts_with("audio/ogg") {
        "ogg"
    } else if ct.starts_with("audio/mpeg") {
        "mp3"
    } else if ct.starts_with("audio/mp4") || ct.starts_with("audio/x-m4a") {
        "m4a"
    } else if ct.starts_with("audio/flac") {
        "flac"
    } else {
        "webm"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_content_types_to_extensions() {
        assert_eq!(
            ext_from_content_type(Some("audio/webm;codecs=opus")),
            "webm"
        );
        assert_eq!(ext_from_content_type(Some("audio/ogg;codecs=opus")), "ogg");
        assert_eq!(ext_from_content_type(Some("audio/wav")), "wav");
        assert_eq!(ext_from_content_type(Some("audio/mpeg")), "mp3");
        assert_eq!(ext_from_content_type(None), "webm");
    }

    #[tokio::test]
    async fn empty_audio_is_rejected() {
        let h = HexTranscriber::from_env();
        assert!(h.transcribe(&[], "webm").await.is_err());
    }
}
