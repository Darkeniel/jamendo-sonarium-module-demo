//! Capacidad `browse`: pistas de un álbum y álbumes de un artista.

use module_sdk::module_api::error::ModuleError;
use module_sdk::paging::KindCursor;
use module_sdk::prelude::*;
use module_sdk::url::encode;

use crate::api;
use crate::errors::unavailable;
use crate::mapping::{ApiAlbum, ApiAlbumWithTracks};

pub fn run(
    target: &BrowseTarget,
    cursor: Option<&Cursor>,
    page_size: u32,
) -> Result<Page<RemoteItem>, ModuleError> {
    match target {
        BrowseTarget::Album { remote_id } => album_tracks(remote_id, cursor, page_size),
        BrowseTarget::Artist { remote_id } => artist_albums(remote_id, cursor, page_size),
        BrowseTarget::List { .. } => Err(unavailable("Jamendo module has no lists")),
    }
}

/// Jamendo devuelve todas las pistas del álbum de una vez; el cursor sólo reparte la lista.
fn album_tracks(
    remote_id: &str,
    cursor: Option<&Cursor>,
    page_size: u32,
) -> Result<Page<RemoteItem>, ModuleError> {
    let kind_cursor = KindCursor::from_host(cursor, ItemKind::Track)?;
    let params = [("id", encode(remote_id)), ("limit", "1".to_owned())];
    let album = api::get::<ApiAlbumWithTracks>("albums/tracks", &params)?
        .into_iter()
        .next()
        .ok_or_else(|| unavailable(format!("album {remote_id} not found")))?;
    let (items, next) = kind_cursor.slice(album.track_items(), None, page_size as usize);
    Ok(Page {
        items,
        next: next.map(|c| c.encode()),
    })
}

fn artist_albums(
    remote_id: &str,
    cursor: Option<&Cursor>,
    page_size: u32,
) -> Result<Page<RemoteItem>, ModuleError> {
    let kind_cursor = KindCursor::from_host(cursor, ItemKind::Album)?;
    let extra = [
        ("artist_id", encode(remote_id)),
        ("type", "album+single".to_owned()),
        ("order", "releasedate_desc".to_owned()),
        ("imagesize", api::COVER_SIZE.to_owned()),
    ];
    api::page(
        "albums",
        &kind_cursor,
        page_size,
        &extra,
        ApiAlbum::into_remote_item,
    )
}
