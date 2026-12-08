//! Capacidad `favorites`: favoritos guardados en el almacén clave-valor del propio módulo,
//! sin cuenta de Jamendo. Cada favorito es una clave `fav:<tipo>:<id>` con la hora en que se
//! marcó; los metadatos se piden a la API al listar, así siempre están al día.

use module_sdk::module_api::error::ModuleError;
use module_sdk::module_api::types::KvValue;
use module_sdk::prelude::*;
use module_sdk::{clock, kv};

use crate::metadata;

const PREFIX: &str = "fav:";
/// Favoritos por página de `favorites_list` (máximo del host).
const PAGE_SIZE: usize = 50;

fn parse_kind(text: &str) -> Option<ItemKind> {
    [ItemKind::Track, ItemKind::Album, ItemKind::Artist]
        .into_iter()
        .find(|k| k.as_str() == text)
}

fn storage_key(kind: ItemKind, remote_id: &str) -> String {
    format!("{PREFIX}{}:{remote_id}", kind.as_str())
}

fn parse_key(key: &str) -> Option<ItemKey> {
    let (kind, id) = key.strip_prefix(PREFIX)?.split_once(':')?;
    ItemKey::new(parse_kind(kind)?, id).ok()
}

pub fn set(kind: ItemKind, remote_id: &str, favorite: bool) -> Result<(), ModuleError> {
    let key = storage_key(kind, remote_id);
    if favorite {
        kv::set(key, KvValue::Int(clock::unix_ms()?))
    } else {
        kv::delete(key)
    }
}

/// Favoritos guardados, del más reciente al más antiguo.
fn stored() -> Result<Vec<ItemKey>, ModuleError> {
    let mut entries = Vec::new();
    for key in kv::list()? {
        let Some(item_key) = parse_key(&key) else {
            continue;
        };
        let marked_at = match kv::get(key)? {
            Some(KvValue::Int(ms)) => ms,
            _ => 0,
        };
        entries.push((marked_at, item_key));
    }
    entries.sort_by_key(|entry| std::cmp::Reverse(entry.0));
    Ok(entries.into_iter().map(|(_, key)| key).collect())
}

fn offset_of(cursor: Option<&Cursor>) -> Result<usize, ModuleError> {
    match cursor {
        None => Ok(0),
        Some(Cursor(text)) => text
            .parse()
            .map_err(|_| module_sdk::errors::bad_cursor(text)),
    }
}

pub fn list(cursor: Option<&Cursor>) -> Result<Page<RemoteItem>, ModuleError> {
    let keys = stored()?;
    let start = offset_of(cursor)?.min(keys.len());
    let end = (start + PAGE_SIZE).min(keys.len());
    let page_keys = &keys[start..end];

    // Sólo se conservan los elementos guardados, en el orden en que se marcaron.
    let mut found: Vec<(usize, RemoteItem)> = metadata::run(page_keys)?
        .into_iter()
        .filter_map(|item| {
            page_keys
                .iter()
                .position(|k| *k == item.key)
                .map(|i| (i, item))
        })
        .collect();
    found.sort_by_key(|(index, _)| *index);
    let found = found.into_iter().map(|(_, item)| item).collect();
    let next = (end < keys.len()).then(|| Cursor(end.to_string()));
    Ok(Page { items: found, next })
}
