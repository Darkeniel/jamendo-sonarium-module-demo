//! Capacidad `stream`: descriptor de fuente progresivo de una pista.

use module_sdk::module_api::descriptor::{Access, Codec, Container, SourceKind};
use module_sdk::module_api::error::ModuleError;
use module_sdk::prelude::*;
use module_sdk::url::encode;

use crate::api;
use crate::errors::unavailable;
use crate::mapping::ApiTrack;

/// Frecuencia que se declara: Jamendo no publica la del archivo y sus pistas son de 44,1 kHz.
const SAMPLE_RATE_HZ: u32 = 44_100;

/// Formato de audio de Jamendo y cómo se describe al host.
struct Format {
    label: &'static str,
    param: &'static str,
    container: Container,
    codec: Codec,
}

const FORMATS: [Format; 4] = [
    Format {
        label: "MP3 96 kbps",
        param: "mp31",
        container: Container::Mp3,
        codec: Codec::Mp3,
    },
    Format {
        label: "MP3 VBR",
        param: "mp32",
        container: Container::Mp3,
        codec: Codec::Mp3,
    },
    Format {
        label: "OGG Vorbis",
        param: "ogg",
        container: Container::Ogg,
        codec: Codec::Vorbis,
    },
    Format {
        label: "FLAC",
        param: "flac",
        container: Container::Flac,
        codec: Codec::Flac,
    },
];

/// Calidad por omisión: FLAC (último de `FORMATS`).
const DEFAULT_FORMAT: usize = 3;

fn pick_format(preferred: Option<&str>) -> &'static Format {
    preferred
        .and_then(|label| FORMATS.iter().find(|f| f.label == label))
        .unwrap_or(&FORMATS[DEFAULT_FORMAT])
}

pub fn run(
    remote_id: &str,
    preferred_quality: Option<&str>,
) -> Result<SourceDescriptor, ModuleError> {
    let format = pick_format(preferred_quality);
    let params = [
        ("id", encode(remote_id)),
        ("audioformat", format.param.to_owned()),
        ("type", "single+albumtrack".to_owned()),
        ("limit", "1".to_owned()),
    ];
    let track = api::get::<ApiTrack>("tracks", &params)?
        .into_iter()
        .next()
        .ok_or_else(|| unavailable(format!("track {remote_id} not found")))?;

    if !track.audio.starts_with(api::MEDIA_PREFIX) {
        return Err(unavailable(format!("track {remote_id} has no stream")));
    }
    if track.duration == 0 {
        return Err(unavailable(format!("track {remote_id} has no duration")));
    }
    Ok(SourceDescriptor {
        source: SourceKind::Progressive {
            url: track.audio,
            headers: Vec::new(),
        },
        container: format.container,
        codec: format.codec,
        sample_rate_hz: SAMPLE_RATE_HZ,
        bits_per_sample: None,
        duration_ms: track.duration * 1000,
        access: Access::Full,
        quality: Some(format.label.to_owned()),
        encryption: None,
    })
}
