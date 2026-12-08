//! Capacidad `search`: pistas, álbumes y artistas.

use module_sdk::module_api::error::ModuleError;
use module_sdk::paging::KindCursor;
use module_sdk::prelude::*;
use module_sdk::search as plan;
use module_sdk::url::encode;

use crate::api;
use crate::mapping::{ApiAlbum, ApiArtist, ApiTrack};

pub fn run(
    query: &str,
    kinds: &[ItemKind],
    page_size: u32,
    cursor: Option<&Cursor>,
) -> Result<SearchResults, ModuleError> {
    let mut results = SearchResults::default();
    for kind_cursor in plan::plan(kinds, cursor)? {
        let page = fetch(query, &kind_cursor, page_size)?;
        plan::put(&mut results, kind_cursor.kind, page);
    }
    Ok(results)
}

fn fetch(
    query: &str,
    cursor: &KindCursor,
    page_size: u32,
) -> Result<Page<RemoteItem>, ModuleError> {
    let text = encode(query);
    match cursor.kind {
        ItemKind::Track => {
            let extra = [
                ("search", text),
                ("type", "single+albumtrack".to_owned()),
                ("imagesize", api::COVER_SIZE.to_owned()),
            ];
            api::page(
                "tracks",
                cursor,
                page_size,
                &extra,
                ApiTrack::into_remote_item,
            )
        }
        ItemKind::Album => {
            let extra = [
                ("namesearch", text),
                ("type", "album+single".to_owned()),
                ("imagesize", api::COVER_SIZE.to_owned()),
            ];
            api::page(
                "albums",
                cursor,
                page_size,
                &extra,
                ApiAlbum::into_remote_item,
            )
        }
        ItemKind::Artist => {
            let extra = [("namesearch", text)];
            api::page(
                "artists",
                cursor,
                page_size,
                &extra,
                ApiArtist::into_remote_item,
            )
        }
    }
}
