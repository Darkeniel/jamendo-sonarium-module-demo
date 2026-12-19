//! Capacidad `recommendations`: listas de descubrimiento (populares y por género).

use module_sdk::module_api::error::ModuleError;
use module_sdk::module_api::messages::HTTP_BATCH_MAX;
use module_sdk::module_api::text::Localized;
use module_sdk::paging::KindCursor;
use module_sdk::prelude::*;
use module_sdk::url::encode;
use module_sdk::{cache, http};
use std::time::Duration;

use crate::api;
use crate::errors::unavailable;
use crate::mapping::ApiTrack;

/// Orden de popularidad de Jamendo, con su título en inglés y español.
const CHARTS: [(&str, &str, &str); 3] = [
    (
        "popularity_week",
        "Popular this week",
        "Popular esta semana",
    ),
    ("popularity_month", "Popular this month", "Popular este mes"),
    (
        "popularity_total",
        "Popular of all time",
        "Popular de siempre",
    ),
];

/// Géneros destacados de Jamendo (los de su selección editorial).
const GENRES: [(&str, &str, &str); 12] = [
    ("lounge", "Lounge", "Lounge"),
    ("classical", "Classical", "Clásica"),
    ("electronic", "Electronic", "Electrónica"),
    ("jazz", "Jazz", "Jazz"),
    ("pop", "Pop", "Pop"),
    ("hiphop", "Hip hop", "Hip hop"),
    ("relaxation", "Relaxation", "Relajación"),
    ("rock", "Rock", "Rock"),
    ("songwriter", "Singer-songwriter", "Cantautor"),
    ("world", "World", "Mundo"),
    ("metal", "Metal", "Metal"),
    ("soundtrack", "Soundtrack", "Banda sonora"),
];

const CHART_PREFIX: &str = "chart:";
/// `latest:all` (todo Jamendo) o `latest:<género>`.
const LATEST_PREFIX: &str = "latest:";
const LATEST_ALL: &str = "all";

/// Tiempo de vida en caché de una página de lista: las novedades cambian más a menudo.
const LATEST_TTL: Duration = Duration::from_secs(15 * 60);
const LIST_TTL: Duration = Duration::from_secs(30 * 60);
const GENRE_PREFIX: &str = "genre:";
/// Las portadas de las listas cambian poco: se guardan 6 horas.
const ARTWORK_TTL: Duration = Duration::from_secs(6 * 3600);

fn mix(remote_id: String, title: &str, subtitle: &str) -> RemoteCollection {
    let key = CollectionKey {
        kind: CollectionKind::Mix,
        remote_id,
    };
    let mut collection = RemoteCollection::new(key, title);
    collection.subtitle = Some(subtitle.to_owned());
    collection
}

fn shelf(key: &str, en: &str, es: &str, items: Vec<RemoteCollection>) -> RecommendationShelf {
    RecommendationShelf {
        key: key.to_owned(),
        title: Localized::new(en).with("es", es),
        items,
        albums: Vec::new(),
    }
}

pub fn shelves() -> Vec<RecommendationShelf> {
    let charts = CHARTS
        .iter()
        .map(|(id, en, _)| mix(format!("{CHART_PREFIX}{id}"), en, "Jamendo"))
        .collect();
    let genres = GENRES
        .iter()
        .map(|(id, en, _)| mix(format!("{GENRE_PREFIX}{id}"), en, "Jamendo"))
        .collect();
    let mut latest = vec![mix(
        format!("{LATEST_PREFIX}{LATEST_ALL}"),
        "Latest releases",
        "Jamendo",
    )];
    latest.extend(GENRES.iter().map(|(id, en, _)| {
        mix(
            format!("{LATEST_PREFIX}{id}"),
            &format!("New {en}"),
            "Jamendo",
        )
    }));
    let mut shelves = vec![
        shelf("latest", "Latest releases", "Últimos lanzamientos", latest),
        shelf(
            "popular",
            "Popular on Jamendo",
            "Popular en Jamendo",
            charts,
        ),
        shelf("genres", "Genres", "Géneros", genres),
    ];
    fill_artwork(&mut shelves);
    shelves
}

/// Pone a cada lista la portada de su primera pista. Es sólo decorativo: una lista cuya
/// portada no se puede obtener se muestra sin ella.
fn fill_artwork(shelves: &mut [RecommendationShelf]) {
    let mut missing = Vec::new();
    for item in shelves.iter_mut().flat_map(|s| s.items.iter_mut()) {
        match cache::get_json::<String>(&artwork_key(&item.key.remote_id)) {
            Some(url) => item.artwork_url = Some(url),
            None => missing.push(item),
        }
    }
    for chunk in missing.chunks_mut(HTTP_BATCH_MAX) {
        let requests: Vec<HttpRequest> = chunk
            .iter()
            .filter_map(|item| first_track_url(&item.key.remote_id).ok().map(http::get))
            .collect();
        // Si algún identificador no da URL, el lote no cuadra: se omite sin portadas.
        if requests.len() != chunk.len() {
            continue;
        }
        let Ok(results) = http::send(requests) else {
            continue;
        };
        for (item, result) in chunk.iter_mut().zip(results) {
            let artwork = result
                .ok()
                .and_then(|r| api::parse::<ApiTrack>(&r, "tracks").ok())
                .and_then(|tracks| tracks.into_iter().map(|t| t.image).find(|i| !i.is_empty()));
            if let Some(url) = artwork {
                cache::set_json(&artwork_key(&item.key.remote_id), &url, ARTWORK_TTL);
                item.artwork_url = Some(url);
            }
        }
    }
}

fn artwork_key(remote_id: &str) -> String {
    format!("art:{remote_id}")
}

/// URL de la primera pista de una lista, con su portada.
fn first_track_url(remote_id: &str) -> Result<String, ModuleError> {
    let (_, mut params) = query_of(remote_id)?;
    params.push(("type", "single+albumtrack".to_owned()));
    params.push(("imagesize", api::COVER_SIZE.to_owned()));
    params.push(("limit", "1".to_owned()));
    api::url("tracks", &params)
}

type Query = (RemoteCollection, Vec<(&'static str, String)>);

/// Parámetros de la consulta de `/tracks/` de una lista; error si el identificador no es nuestro.
fn query_of(remote_id: &str) -> Result<Query, ModuleError> {
    if let Some(metric) = remote_id.strip_prefix(CHART_PREFIX)
        && let Some((id, en, _)) = CHARTS.iter().find(|(id, ..)| *id == metric)
    {
        let params = vec![("order", encode(id)), ("groupby", "artist_id".to_owned())];
        return Ok((mix(remote_id.to_owned(), en, "Jamendo"), params));
    }
    if let Some(tag) = remote_id.strip_prefix(GENRE_PREFIX)
        && let Some((id, en, _)) = GENRES.iter().find(|(id, ..)| *id == tag)
    {
        let params = vec![
            ("tags", encode(id)),
            ("featured", "1".to_owned()),
            ("boost", "popularity_month".to_owned()),
            ("groupby", "artist_id".to_owned()),
        ];
        return Ok((mix(remote_id.to_owned(), en, "Jamendo"), params));
    }
    if let Some(tag) = remote_id.strip_prefix(LATEST_PREFIX) {
        return latest_query(remote_id, tag);
    }
    Err(unavailable(format!("unknown list {remote_id}")))
}

/// Pistas más recientes, de todo Jamendo o de un género, una por artista.
fn latest_query(remote_id: &str, tag: &str) -> Result<Query, ModuleError> {
    let mut params = vec![
        ("order", "releasedate_desc".to_owned()),
        ("groupby", "artist_id".to_owned()),
    ];
    let title = if tag == LATEST_ALL {
        "Latest releases".to_owned()
    } else {
        let (id, en, _) = GENRES
            .iter()
            .find(|(id, ..)| *id == tag)
            .ok_or_else(|| unavailable(format!("unknown list {remote_id}")))?;
        params.push(("tags", encode(id)));
        format!("New {en}")
    };
    Ok((mix(remote_id.to_owned(), &title, "Jamendo"), params))
}

pub fn items(
    collection: &CollectionKey,
    cursor: Option<&Cursor>,
    page_size: u32,
) -> Result<(Option<RemoteCollection>, Page<CollectionEntry>), ModuleError> {
    let (header, mut params) = query_of(&collection.remote_id)?;
    params.push(("type", "single+albumtrack".to_owned()));
    params.push(("imagesize", api::COVER_SIZE.to_owned()));
    let kind_cursor = KindCursor::from_host(cursor, ItemKind::Track)?;
    let page = cached_page(&collection.remote_id, &kind_cursor, page_size, &params)?;
    let entries = page
        .items
        .into_iter()
        .map(|item| CollectionEntry {
            item,
            entry_id: None,
        })
        .collect();
    // La cabecera sólo se envía con la primera página.
    let header = cursor.is_none().then_some(header);
    Ok((
        header,
        Page {
            items: entries,
            next: page.next,
        },
    ))
}

/// Página de la lista desde la caché del módulo o, si falta o caducó, desde la API.
/// `remote_id` ya está validado por `query_of`, así que la clave tiene un tamaño acotado.
fn cached_page(
    remote_id: &str,
    cursor: &KindCursor,
    page_size: u32,
    params: &[(&str, String)],
) -> Result<Page<RemoteItem>, ModuleError> {
    let offset = api::offset_of(cursor)?;
    let limit = api::page_limit(page_size);
    let key = format!("list:{remote_id}:{offset}:{limit}");
    let ttl = if remote_id.starts_with(LATEST_PREFIX) {
        LATEST_TTL
    } else {
        LIST_TTL
    };
    cache::cached_json(&key, ttl, || {
        api::page(
            "tracks",
            cursor,
            page_size,
            params,
            ApiTrack::into_remote_item,
        )
    })
}
