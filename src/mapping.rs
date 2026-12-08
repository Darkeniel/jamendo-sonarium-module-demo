//! JSON de Jamendo → `RemoteItem`.

use module_sdk::parse::year;
use module_sdk::prelude::*;
use serde::{Deserialize, Deserializer};

/// Jamendo mezcla números y textos (`"duration":272` y `"duration":"192"`) y a veces `null`.
#[derive(Deserialize)]
#[serde(untagged)]
enum Loose {
    Text(String),
    Number(u64),
    Null,
}

fn flex_string<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(match Loose::deserialize(d)? {
        Loose::Text(text) => text,
        Loose::Number(n) => n.to_string(),
        Loose::Null => String::new(),
    })
}

fn flex_u64<'de, D: Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
    Ok(match Loose::deserialize(d)? {
        Loose::Text(text) => text.trim().parse().unwrap_or(0),
        Loose::Number(n) => n,
        Loose::Null => 0,
    })
}

fn non_empty(text: String) -> Option<String> {
    (!text.trim().is_empty()).then_some(text)
}

#[derive(Deserialize, Default)]
pub struct ApiTrack {
    #[serde(default, deserialize_with = "flex_string")]
    pub id: String,
    #[serde(default, deserialize_with = "flex_string")]
    pub name: String,
    #[serde(default, deserialize_with = "flex_u64")]
    pub duration: u64,
    #[serde(default, deserialize_with = "flex_string")]
    pub artist_name: String,
    #[serde(default, deserialize_with = "flex_string")]
    pub album_name: String,
    #[serde(default, deserialize_with = "flex_string")]
    pub album_id: String,
    #[serde(default, deserialize_with = "flex_string")]
    pub image: String,
    #[serde(default, deserialize_with = "flex_u64")]
    pub position: u64,
    #[serde(default, deserialize_with = "flex_string")]
    pub releasedate: String,
    #[serde(default, deserialize_with = "flex_string")]
    pub audio: String,
}

impl ApiTrack {
    pub fn into_remote_item(self) -> Option<RemoteItem> {
        let key = ItemKey::new(ItemKind::Track, self.id).ok()?;
        let mut item = RemoteItem::new(key);
        item.title = non_empty(self.name);
        item.artists = non_empty(self.artist_name).into_iter().collect();
        item.album = non_empty(self.album_name);
        item.album_remote_id = non_empty(self.album_id);
        item.duration_ms = (self.duration > 0).then(|| self.duration * 1000);
        item.track_number = u32::try_from(self.position).ok().filter(|n| *n > 0);
        item.artwork_url = non_empty(self.image);
        item.release_year = year(&self.releasedate);
        Some(item)
    }
}

#[derive(Deserialize)]
pub struct ApiAlbum {
    #[serde(default, deserialize_with = "flex_string")]
    pub id: String,
    #[serde(default, deserialize_with = "flex_string")]
    pub name: String,
    #[serde(default, deserialize_with = "flex_string")]
    pub artist_name: String,
    #[serde(default, deserialize_with = "flex_string")]
    pub image: String,
    #[serde(default, deserialize_with = "flex_string")]
    pub releasedate: String,
}

impl ApiAlbum {
    pub fn into_remote_item(self) -> Option<RemoteItem> {
        let key = ItemKey::new(ItemKind::Album, self.id).ok()?;
        let mut item = RemoteItem::new(key);
        item.title = non_empty(self.name);
        item.artists = non_empty(self.artist_name).into_iter().collect();
        item.artwork_url = non_empty(self.image);
        item.release_year = year(&self.releasedate);
        Some(item)
    }
}

/// Álbum de `/albums/tracks/`: sus pistas vienen sin artista, álbum ni portada propios.
#[derive(Deserialize)]
pub struct ApiAlbumWithTracks {
    #[serde(flatten)]
    pub album: ApiAlbum,
    #[serde(default)]
    pub tracks: Vec<ApiTrack>,
}

impl ApiAlbumWithTracks {
    /// Pistas del álbum con los datos que Jamendo sólo da a nivel de álbum.
    pub fn track_items(self) -> Vec<RemoteItem> {
        let ApiAlbumWithTracks { album, tracks } = self;
        tracks
            .into_iter()
            .map(|mut track| {
                track.artist_name.clone_from(&album.artist_name);
                track.album_name.clone_from(&album.name);
                track.album_id.clone_from(&album.id);
                track.image.clone_from(&album.image);
                track.releasedate.clone_from(&album.releasedate);
                track
            })
            .filter_map(ApiTrack::into_remote_item)
            .collect()
    }
}

#[derive(Deserialize)]
pub struct ApiArtist {
    #[serde(default, deserialize_with = "flex_string")]
    pub id: String,
    #[serde(default, deserialize_with = "flex_string")]
    pub name: String,
    #[serde(default, deserialize_with = "flex_string")]
    pub image: String,
}

impl ApiArtist {
    pub fn into_remote_item(self) -> Option<RemoteItem> {
        let key = ItemKey::new(ItemKind::Artist, self.id).ok()?;
        let mut item = RemoteItem::new(key);
        item.title = non_empty(self.name);
        item.artwork_url = non_empty(self.image);
        Some(item)
    }
}
