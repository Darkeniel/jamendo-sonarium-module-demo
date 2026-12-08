//! Peticiones a la API v3.0 de Jamendo y paginación por desplazamiento.

use module_sdk::module_api::error::ModuleError;
use module_sdk::paging::KindCursor;
use module_sdk::prelude::*;
use module_sdk::rest::{decode, get_json};
use module_sdk::url::encode;
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::errors::{self, Headers};

pub const API_BASE: &str = "https://api.jamendo.com/v3.0";
/// Prefijo de las URL de audio que acepta el módulo (su único dominio de medios).
pub const MEDIA_PREFIX: &str = "https://prod-1.storage.jamendo.com/";
/// Máximo de elementos por página que pide el host.
pub const MAX_PAGE: u32 = 50;
/// Tamaño de portada que se pide a Jamendo (px); su valor por omisión es 300.
pub const COVER_SIZE: &str = "500";

/// Client ID de Jamendo, fijado al compilar.
const CLIENT_ID: Option<&str> = option_env!("SONARIUM_JAMENDO_CLIENT_ID");

#[derive(Deserialize)]
#[serde(bound = "T: DeserializeOwned")]
struct Envelope<T> {
    headers: Headers,
    #[serde(default = "Vec::new")]
    results: Vec<T>,
}

/// URL de `GET /<path>/` con el Client ID y los parámetros ya codificados en porcentaje.
pub fn url(path: &str, params: &[(&str, String)]) -> Result<String, ModuleError> {
    let client_id = CLIENT_ID
        .filter(|id| !id.is_empty())
        .ok_or_else(errors::missing_client_id)?;
    let mut url = format!(
        "{API_BASE}/{path}/?client_id={}&format=json",
        encode(client_id)
    );
    for (key, value) in params {
        url.push('&');
        url.push_str(key);
        url.push('=');
        url.push_str(value);
    }
    Ok(url)
}

/// Resultados de una respuesta de la API, con sus errores HTTP y de aplicación.
pub fn parse<T: DeserializeOwned>(
    response: &HttpResponse,
    path: &str,
) -> Result<Vec<T>, ModuleError> {
    let envelope: Envelope<T> = decode(response, path)?;
    errors::check(&envelope.headers)?;
    Ok(envelope.results)
}

/// `GET /<path>/` con los parámetros ya codificados en porcentaje.
pub fn get<T: DeserializeOwned>(
    path: &str,
    params: &[(&str, String)],
) -> Result<Vec<T>, ModuleError> {
    let envelope: Envelope<T> = get_json(&url(path, params)?)?;
    errors::check(&envelope.headers)?;
    Ok(envelope.results)
}

/// Varios identificadores en un parámetro, separados por `+` como indica la documentación.
pub fn ids_param(ids: &[&str]) -> String {
    ids.iter()
        .map(|id| encode(id))
        .collect::<Vec<_>>()
        .join("+")
}

pub fn page_limit(page_size: u32) -> u32 {
    page_size.clamp(1, MAX_PAGE)
}

/// Desplazamiento guardado en el cursor (0 en la primera página).
pub fn offset_of(cursor: &KindCursor) -> Result<u32, ModuleError> {
    match cursor.token.as_deref() {
        None => Ok(0),
        Some(text) => text
            .parse()
            .map_err(|_| module_sdk::errors::bad_cursor(text)),
    }
}

/// Cursor de la página siguiente; ninguno si la actual no llegó llena.
fn next_cursor(kind: ItemKind, offset: u32, limit: u32, count: usize) -> Option<KindCursor> {
    let full = u32::try_from(count).is_ok_and(|n| n >= limit);
    full.then(|| KindCursor {
        kind,
        skip: 0,
        token: Some((offset + limit).to_string()),
    })
}

/// Una página de `path` convertida con `to_item`; los elementos que no se convierten se descartan.
pub fn page<T: DeserializeOwned>(
    path: &str,
    cursor: &KindCursor,
    page_size: u32,
    extra: &[(&str, String)],
    to_item: impl Fn(T) -> Option<RemoteItem>,
) -> Result<Page<RemoteItem>, ModuleError> {
    let limit = page_limit(page_size);
    let offset = offset_of(cursor)?;
    let mut params = vec![("limit", limit.to_string()), ("offset", offset.to_string())];
    params.extend(extra.iter().map(|(k, v)| (*k, v.clone())));
    let raw: Vec<T> = get(path, &params)?;
    let next = next_cursor(cursor.kind, offset, limit, raw.len()).map(|c| c.encode());
    let items = raw.into_iter().filter_map(to_item).collect();
    Ok(Page { items, next })
}
