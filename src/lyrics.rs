//! Capacidad `lyrics`: letra en texto plano que publica el artista en Jamendo.

use module_sdk::module_api::error::ModuleError;
use module_sdk::prelude::*;
use module_sdk::url::encode;
use serde::Deserialize;

use crate::api;
use crate::errors::unavailable;

const PROVIDER: &str = "Jamendo";

#[derive(Deserialize)]
struct ApiLyrics {
    #[serde(default)]
    lyrics: Option<String>,
}

pub fn run(item: &ItemKey) -> Result<LyricsReply, ModuleError> {
    if item.kind != ItemKind::Track {
        return Ok(LyricsReply::without_text(LyricsStatus::Unavailable));
    }
    let params = [
        ("id", encode(&item.remote_id)),
        ("include", "lyrics".to_owned()),
        ("type", "single+albumtrack".to_owned()),
        ("limit", "1".to_owned()),
    ];
    let track = api::get::<ApiLyrics>("tracks", &params)?
        .into_iter()
        .next()
        .ok_or_else(|| unavailable(format!("track {} not found", item.remote_id)))?;

    Ok(match track.lyrics.as_deref().and_then(clean) {
        Some(plain) => LyricsReply {
            plain: Some(plain),
            lrc: None,
            direction: TextDirection::Ltr,
            provider: Some(PROVIDER.to_owned()),
            status: LyricsStatus::Available,
        },
        None => LyricsReply::without_text(LyricsStatus::Unavailable),
    })
}

/// Normaliza los saltos de línea (Jamendo usa `\r\n`) y recorta a los límites del host.
/// Devuelve `None` si no queda texto.
fn clean(raw: &str) -> Option<String> {
    let mut text = String::new();
    for line in raw.lines().take(LYRICS_MAX_LINES) {
        let line = line.trim_end();
        if text.len() + line.len() + 1 > LYRICS_PLAIN_MAX_BYTES {
            break;
        }
        text.push_str(line);
        text.push('\n');
    }
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::clean;

    #[test]
    fn clean_normalizes_and_rejects_blank() {
        assert_eq!(clean("a\r\nb  \r\n\r\n").as_deref(), Some("a\nb"));
        assert_eq!(clean(" \r\n "), None);
        assert_eq!(
            clean(&"x\n".repeat(5000)).map(|t| t.lines().count()),
            Some(2000)
        );
    }
}
