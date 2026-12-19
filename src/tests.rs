//! Pruebas con un host simulado. Se ejecutan con `SONARIUM_JAMENDO_CLIENT_ID=test`.

use super::*;
use module_sdk::abi::handle_bytes;
use module_sdk::ffi::native::{HostGuard, set_host};
use module_sdk::module_api::codec::{decode, encode};
use module_sdk::module_api::descriptor::{Access, Codec, Container};
use module_sdk::module_api::manifest::Manifest;
use module_sdk::module_api::messages::{CacheGetRequest, CacheGetResponse, CacheSetRequest, Empty};
use module_sdk::module_api::messages::{
    HostToModule, HttpSendRequest, HttpSendResponse, Import, ImportReply, ModuleReply, Outcome,
    ReplyPayload,
};
use module_sdk::module_api::version::{HOST_API, is_compatible};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

const TRACKS: &str = r#"{"headers":{"code":0,"error_message":"","results_count":2},"results":[
  {"id":"1848357","name":"Mañana","lyrics":"line one\r\nline two\r\n","duration":272,"artist_name":"fankel","album_name":"Mañana",
   "album_id":"368084","image":"https://usercontent.jamendo.com/x","releasedate":"2020-05-01",
   "audio":"https://prod-1.storage.jamendo.com/?trackid=1848357&format=mp32&from=app-test"},
  {"id":"1880336","name":"Single","duration":"147","artist_name":"Lofi","album_id":"",
   "audio":"https://prod-1.storage.jamendo.com/?trackid=1880336&format=mp32&from=app-test"}]}"#;

const ALBUM: &str = r#"{"headers":{"code":0},"results":[{"id":"104336","name":"Season One",
  "artist_name":"WE ARE FM","image":"https://usercontent.jamendo.com/a","releasedate":"2011-12-29",
  "tracks":[{"id":"887202","position":"10","name":"Press Record","duration":"192"},
            {"id":"887203","position":"3","name":"No Words","duration":"338"}]}]}"#;

fn service(url: &str) -> (u16, String) {
    let body = if url.contains("/albums/tracks/") {
        ALBUM
    } else if url.contains("/tracks/") {
        TRACKS
    } else if url.contains("/artists/") {
        r#"{"headers":{"code":0},"results":[{"id":"376782","name":"WE ARE FM"}]}"#
    } else {
        return (404, "{}".into());
    };
    (200, body.to_owned())
}

fn install_service() -> (HostGuard, Rc<RefCell<Vec<String>>>) {
    let urls = Rc::new(RefCell::new(Vec::new()));
    let seen = urls.clone();
    let cache = Rc::new(RefCell::new(HashMap::<String, Vec<u8>>::new()));
    let guard = set_host(move |import, bytes| {
        match import {
            Import::CacheGet => {
                let r: CacheGetRequest = decode(bytes).unwrap();
                let value = cache.borrow().get(&r.key).cloned();
                let reply: ImportReply<CacheGetResponse> = Outcome::Ok {
                    value: CacheGetResponse { value },
                };
                return encode(&reply).unwrap();
            }
            Import::CacheSet => {
                let r: CacheSetRequest = decode(bytes).unwrap();
                assert!(r.ttl_secs > 0);
                cache.borrow_mut().insert(r.key, r.value);
                let reply: ImportReply<Empty> = Outcome::Ok { value: Empty {} };
                return encode(&reply).unwrap();
            }
            other => assert_eq!(other, Import::HttpSend),
        }
        let batch: HttpSendRequest = decode(bytes).unwrap();
        let results = batch
            .requests
            .iter()
            .map(|r| {
                seen.borrow_mut().push(r.url.clone());
                let (status, body) = service(&r.url);
                Outcome::Ok {
                    value: HttpResponse {
                        status,
                        headers: vec![("Content-Type".into(), "application/json".into())],
                        body: body.into_bytes(),
                    },
                }
            })
            .collect();
        let reply: ImportReply<HttpSendResponse> = Outcome::Ok {
            value: HttpSendResponse { results },
        };
        encode(&reply).unwrap()
    });
    (guard, urls)
}

fn call(msg: HostToModule) -> Result<ReplyPayload, ModuleError> {
    let op = msg.op();
    let reply: ModuleReply = decode(&handle_bytes(&mut Jamendo, &encode(&msg).unwrap())).unwrap();
    reply.into_result_for(op)
}

#[test]
fn search_maps_tracks_and_tolerates_loose_json() {
    let (_g, urls) = install_service();
    let msg = HostToModule::Search {
        query: "lo fi".into(),
        kinds: vec![ItemKind::Track],
        page_size: 2,
        cursor: None,
    };
    let ReplyPayload::Search(results) = call(msg).unwrap() else {
        panic!("unexpected reply")
    };
    let tracks = results.tracks.unwrap();
    assert_eq!(tracks.items.len(), 2);
    assert_eq!(tracks.items[0].duration_ms, Some(272_000));
    assert_eq!(tracks.items[0].release_year, Some(2020));
    assert_eq!(tracks.items[1].duration_ms, Some(147_000));
    assert_eq!(tracks.items[1].album_remote_id, None, "single: no album");
    assert!(tracks.next.is_some(), "full page offers a next one");
    let url = urls.borrow()[0].clone();
    assert!(url.contains("/tracks/?client_id=test&format=json"), "{url}");
    assert!(
        url.contains("search=lo%20fi&type=single+albumtrack") || url.contains("search=lo%20fi")
    );
    assert!(url.contains("limit=2") && url.contains("offset=0"));
}

#[test]
fn browse_album_inherits_album_data() {
    let (_g, _urls) = install_service();
    let msg = HostToModule::Browse {
        target: BrowseTarget::Album {
            remote_id: "104336".into(),
        },
        cursor: None,
        page_size: 50,
    };
    let ReplyPayload::Browse(page) = call(msg).unwrap() else {
        panic!("unexpected reply")
    };
    assert_eq!(page.items.len(), 2);
    assert_eq!(page.items[0].artists, ["WE ARE FM"]);
    assert_eq!(page.items[0].album.as_deref(), Some("Season One"));
    assert_eq!(page.items[0].track_number, Some(10));
    assert!(page.next.is_none());
}

#[test]
fn stream_returns_valid_progressive_descriptor() {
    let (_g, urls) = install_service();
    let msg = HostToModule::StreamDescriptor {
        remote_id: "1848357".into(),
        preferred_quality: Some("FLAC".into()),
    };
    let ReplyPayload::StreamDescriptor(d) = call(msg).unwrap() else {
        panic!("unexpected reply")
    };
    assert_eq!(d.validate(), Ok(()));
    assert_eq!((d.container, d.codec), (Container::Flac, Codec::Flac));
    assert_eq!(d.access, Access::Full);
    assert_eq!(d.duration_ms, 272_000);
    assert!(urls.borrow()[0].contains("audioformat=flac"));
}

#[test]
fn manifest_is_valid_and_matches_cargo_version() {
    let text = format!(
        "{}\n[[files]]\npath = \"module.wasm\"\nsha256 = \"{1}\"\n\n[[files]]\npath = \"assets/jamendo-logo.png\"\nsha256 = \"{1}\"\n\n[[files]]\npath = \"assets/icon.png\"\nsha256 = \"{1}\"\n",
        include_str!("../module.toml"),
        "00".repeat(32)
    );
    let manifest = Manifest::parse(&text).unwrap_or_else(|e| panic!("module.toml invalid: {e}"));
    assert_eq!(manifest.validate(), Ok(()));
    assert!(is_compatible(manifest.api, HOST_API));
    assert_eq!(manifest.version.to_string(), env!("CARGO_PKG_VERSION"));
    let quality = manifest
        .settings
        .iter()
        .find(|s| s.key == "quality")
        .expect("quality setting");
    assert!(format!("{quality:?}").contains("FLAC"));
}

#[test]
fn stream_defaults_to_flac() {
    let (_g, urls) = install_service();
    let msg = HostToModule::StreamDescriptor {
        remote_id: "1848357".into(),
        preferred_quality: None,
    };
    let ReplyPayload::StreamDescriptor(d) = call(msg).unwrap() else {
        panic!("unexpected reply")
    };
    assert_eq!((d.container, d.codec), (Container::Flac, Codec::Flac));
    assert!(urls.borrow()[0].contains("audioformat=flac"));
}

#[test]
fn recommendations_offer_charts_and_genres() {
    let (_g, _urls) = install_service();
    let ReplyPayload::Recommendations { shelves } = call(HostToModule::Recommendations).unwrap()
    else {
        panic!("unexpected reply")
    };
    assert_eq!(shelves.len(), 3);
    assert_eq!(shelves[0].key, "latest");
    assert_eq!(shelves[0].items.len(), 13);
    assert_eq!(shelves[1].items.len(), 3);
    assert_eq!(shelves[2].items.len(), 12);
    assert!(shelves.iter().all(|s| s.validate().is_ok()));
    let first = &shelves[0].items[0];
    assert_eq!(
        first.artwork_url.as_deref(),
        Some("https://usercontent.jamendo.com/x")
    );
    assert!(
        shelves
            .iter()
            .flat_map(|s| &s.items)
            .all(|i| i.artwork_url.is_some())
    );
}

#[test]
fn genre_list_queries_tags_and_sends_header_once() {
    let (_g, urls) = install_service();
    let key = CollectionKey {
        kind: CollectionKind::Mix,
        remote_id: "genre:jazz".into(),
    };
    let msg = HostToModule::CollectionItems {
        collection: key,
        cursor: None,
        page_size: 2,
    };
    let ReplyPayload::CollectionItems { header, page } = call(msg).unwrap() else {
        panic!("unexpected reply")
    };
    assert_eq!(header.unwrap().title, "Jazz");
    assert_eq!(page.items.len(), 2);
    let url = urls.borrow()[0].clone();
    assert!(
        url.contains("tags=jazz") && url.contains("groupby=artist_id"),
        "{url}"
    );

    let bad = CollectionKey {
        kind: CollectionKind::Mix,
        remote_id: "genre:jazz&x=1".into(),
    };
    let msg = HostToModule::CollectionItems {
        collection: bad,
        cursor: None,
        page_size: 2,
    };
    assert!(call(msg).is_err(), "unknown ids are rejected");
}

mod favorites_store {
    use super::*;
    use module_sdk::module_api::messages::{
        ClockNowResponse, Empty, KvDeleteRequest, KvGetRequest, KvGetResponse, KvListResponse,
        KvSetRequest,
    };
    use module_sdk::module_api::types::KvValue;
    use std::collections::BTreeMap;

    fn ok<T: serde::Serialize>(value: T) -> Vec<u8> {
        let reply: ImportReply<T> = Outcome::Ok { value };
        encode(&reply).unwrap()
    }

    /// Host con un almacén clave-valor en memoria, un reloj que avanza y el servicio simulado.
    fn install_host() -> HostGuard {
        let store = Rc::new(RefCell::new(BTreeMap::<String, KvValue>::new()));
        let clock = Rc::new(RefCell::new(1_000_i64));
        set_host(move |import, bytes| match import {
            Import::KvSet => {
                let r: KvSetRequest = decode(bytes).unwrap();
                store.borrow_mut().insert(r.key, r.value);
                ok(Empty {})
            }
            Import::KvGet => {
                let r: KvGetRequest = decode(bytes).unwrap();
                ok(KvGetResponse {
                    value: store.borrow().get(&r.key).cloned(),
                })
            }
            Import::KvDelete => {
                let r: KvDeleteRequest = decode(bytes).unwrap();
                store.borrow_mut().remove(&r.key);
                ok(Empty {})
            }
            Import::KvList => ok(KvListResponse {
                keys: store.borrow().keys().cloned().collect(),
            }),
            Import::ClockNow => {
                *clock.borrow_mut() += 1;
                let now = *clock.borrow();
                ok(ClockNowResponse {
                    unix_ms: now,
                    monotonic_ms: now as u64,
                })
            }
            Import::HttpSend => {
                let batch: HttpSendRequest = decode(bytes).unwrap();
                let results = batch
                    .requests
                    .iter()
                    .map(|r| {
                        let (status, body) = service(&r.url);
                        Outcome::Ok {
                            value: HttpResponse {
                                status,
                                headers: vec![],
                                body: body.into_bytes(),
                            },
                        }
                    })
                    .collect();
                ok(HttpSendResponse { results })
            }
            other => panic!("unexpected import {other:?}"),
        })
    }

    fn set(kind: ItemKind, id: &str, favorite: bool) {
        let msg = HostToModule::FavoriteSet {
            kind,
            remote_id: id.into(),
            favorite,
        };
        call(msg).unwrap();
    }

    fn list(kind: ListKind) -> Page<RemoteItem> {
        let msg = HostToModule::List {
            kind,
            cursor: None,
            page_size: 50,
        };
        let ReplyPayload::List(page) = call(msg).unwrap() else {
            panic!("unexpected reply")
        };
        page
    }

    fn ids(page: &Page<RemoteItem>) -> Vec<&str> {
        page.items
            .iter()
            .map(|i| i.key.remote_id.as_str())
            .collect()
    }

    #[test]
    fn favorites_are_stored_locally_and_listed_per_kind() {
        let _g = install_host();
        set(ItemKind::Track, "1848357", true);
        set(ItemKind::Artist, "376782", true);
        set(ItemKind::Track, "1880336", true);
        set(ItemKind::Track, "1880336", false);

        let tracks = list(ListKind::Track);
        assert_eq!(ids(&tracks), ["1848357"]);
        assert!(tracks.items.iter().all(|i| i.key.kind == ItemKind::Track));
        assert!(tracks.next.is_none());

        assert_eq!(ids(&list(ListKind::Artist)), ["376782"]);
        assert!(list(ListKind::Album).items.is_empty());
    }
}

#[test]
fn lyrics_are_plain_text_from_jamendo() {
    let (_g, urls) = install_service();
    let item = ItemKey::new(ItemKind::Track, "1848357").unwrap();
    let ReplyPayload::Lyrics(reply) = call(HostToModule::Lyrics { item }).unwrap() else {
        panic!("unexpected reply")
    };
    assert_eq!(reply.status, LyricsStatus::Available);
    assert_eq!(reply.plain.as_deref(), Some("line one\nline two"));
    assert_eq!(reply.provider.as_deref(), Some("Jamendo"));
    assert!(urls.borrow()[0].contains("include=lyrics"));
}

#[test]
fn latest_list_orders_by_release_date() {
    let (_g, urls) = install_service();
    for (id, title, tag) in [
        ("latest:all", "Latest releases", None),
        ("latest:rock", "New Rock", Some("tags=rock")),
    ] {
        let key = CollectionKey {
            kind: CollectionKind::Mix,
            remote_id: id.into(),
        };
        let msg = HostToModule::CollectionItems {
            collection: key,
            cursor: None,
            page_size: 2,
        };
        let ReplyPayload::CollectionItems { header, .. } = call(msg).unwrap() else {
            panic!("unexpected reply")
        };
        assert_eq!(header.unwrap().title, title);
        let url = urls.borrow().last().cloned().unwrap();
        assert!(url.contains("order=releasedate_desc"), "{url}");
        assert_eq!(url.contains("tags="), tag.is_some(), "{url}");
    }
    let key = CollectionKey {
        kind: CollectionKind::Mix,
        remote_id: "latest:nope".into(),
    };
    let msg = HostToModule::CollectionItems {
        collection: key,
        cursor: None,
        page_size: 2,
    };
    assert!(call(msg).is_err());
}

#[test]
fn list_pages_are_served_from_cache() {
    let (_g, urls) = install_service();
    let fetch = || {
        let key = CollectionKey {
            kind: CollectionKind::Mix,
            remote_id: "chart:popularity_week".into(),
        };
        let msg = HostToModule::CollectionItems {
            collection: key,
            cursor: None,
            page_size: 2,
        };
        let ReplyPayload::CollectionItems { page, .. } = call(msg).unwrap() else {
            panic!("unexpected reply")
        };
        page
    };
    let first = fetch();
    let second = fetch();
    assert_eq!(first, second);
    assert_eq!(
        urls.borrow().len(),
        1,
        "the second page comes from the cache"
    );
}
