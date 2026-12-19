//! Módulo de Sonarium para Jamendo: búsqueda, exploración, metadatos y streaming.

mod api;
mod browse;
mod collections;
mod errors;
mod favorites;
mod lyrics;
mod mapping;
mod metadata;
mod search;
mod stream;

use module_sdk::prelude::*;

#[derive(Default)]
pub struct Jamendo;

impl Module for Jamendo {
    fn search(
        &mut self,
        query: String,
        kinds: Vec<ItemKind>,
        page_size: u32,
        cursor: Option<Cursor>,
    ) -> Result<SearchResults, ModuleError> {
        search::run(&query, &kinds, page_size, cursor.as_ref())
    }

    fn browse(
        &mut self,
        target: BrowseTarget,
        cursor: Option<Cursor>,
        page_size: u32,
    ) -> Result<Page<RemoteItem>, ModuleError> {
        browse::run(&target, cursor.as_ref(), page_size)
    }

    fn metadata(&mut self, items: Vec<ItemKey>) -> Result<Vec<RemoteItem>, ModuleError> {
        metadata::run(&items)
    }

    fn list(
        &mut self,
        kind: ListKind,
        cursor: Option<Cursor>,
        page_size: u32,
    ) -> Result<Page<RemoteItem>, ModuleError> {
        favorites::list(kind, cursor.as_ref(), page_size)
    }

    fn favorite_set(
        &mut self,
        kind: ItemKind,
        remote_id: String,
        favorite: bool,
    ) -> Result<(), ModuleError> {
        favorites::set(kind, &remote_id, favorite)
    }

    fn lyrics(&mut self, item: ItemKey) -> Result<LyricsReply, ModuleError> {
        lyrics::run(&item)
    }

    fn recommendations(&mut self) -> Result<Vec<RecommendationShelf>, ModuleError> {
        Ok(collections::shelves())
    }

    fn collection_items(
        &mut self,
        collection: CollectionKey,
        cursor: Option<Cursor>,
        page_size: u32,
    ) -> Result<(Option<RemoteCollection>, Page<CollectionEntry>), ModuleError> {
        collections::items(&collection, cursor.as_ref(), page_size)
    }

    fn stream_descriptor(
        &mut self,
        remote_id: String,
        preferred_quality: Option<String>,
    ) -> Result<SourceDescriptor, ModuleError> {
        stream::run(&remote_id, preferred_quality.as_deref())
    }
}

module_sdk::sonarium_module!(Jamendo);

#[cfg(test)]
mod tests;
