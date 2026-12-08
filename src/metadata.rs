//! Capacidad `metadata`: datos de elementos concretos, agrupados por tipo.

use module_sdk::module_api::error::ModuleError;
use module_sdk::prelude::*;

use crate::api;
use crate::mapping::{ApiAlbum, ApiArtist, ApiTrack};

pub fn run(items: &[ItemKey]) -> Result<Vec<RemoteItem>, ModuleError> {
    let mut found = Vec::new();
    for kind in [ItemKind::Track, ItemKind::Album, ItemKind::Artist] {
        let ids: Vec<&str> = items
            .iter()
            .filter(|key| key.kind == kind)
            .map(|key| key.remote_id.as_str())
            .collect();
        for chunk in ids.chunks(api::MAX_PAGE as usize) {
            found.extend(fetch(kind, chunk)?);
        }
    }
    Ok(found)
}

fn fetch(kind: ItemKind, ids: &[&str]) -> Result<Vec<RemoteItem>, ModuleError> {
    let mut params = vec![
        ("id", api::ids_param(ids)),
        ("limit", ids.len().to_string()),
    ];
    let items = match kind {
        ItemKind::Track => {
            params.push(("type", "single+albumtrack".to_owned()));
            params.push(("imagesize", api::COVER_SIZE.to_owned()));
            api::get::<ApiTrack>("tracks", &params)?
                .into_iter()
                .filter_map(ApiTrack::into_remote_item)
                .collect()
        }
        ItemKind::Album => {
            params.push(("type", "album+single".to_owned()));
            params.push(("imagesize", api::COVER_SIZE.to_owned()));
            api::get::<ApiAlbum>("albums", &params)?
                .into_iter()
                .filter_map(ApiAlbum::into_remote_item)
                .collect()
        }
        ItemKind::Artist => api::get::<ApiArtist>("artists", &params)?
            .into_iter()
            .filter_map(ApiArtist::into_remote_item)
            .collect(),
    };
    Ok(items)
}
