# Jamendo for Sonarium

A [Sonarium Player](https://sonariumplayer.com/) module to search, browse and stream free independent music (Creative Commons) from the [Jamendo](https://jamendo.com/) catalog.

> **Notice: this module was "vibecoded".** It was built with AI assistance through *vibe coding*. It may contain bugs or unexpected behavior. Review the code before using it anywhere that matters, and use it at your own risk.

## Features

- Search, browse, metadata, lyrics and recommendations.
- Library and favorites.
- Streaming with configurable quality: MP3 96 kbps, MP3 VBR, OGG Vorbis and FLAC (default: FLAC).
- No user authentication required (`auth.method = "none"`).

## Module info

| Field | Value |
|-------|-------|
| ID | `com.darkeniel.jamendo` |
| Version | 0.6.2 |
| Author | Darkeniel |
| Minimum SDK API | 1.2 |
| Permissions | `network`, `storage.kv`, `storage.cache` |
| API domains | `api.jamendo.com`, `usercontent.jamendo.com` |
| Media domains | `prod-1.storage.jamendo.com` |

## Building

Requirements: Rust (2024 edition), the `wasm32-unknown-unknown` target, and the local Sonarium Player module SDK (`../.sonarium-sdk/v1/module-sdk`, installed by `install_module_sdk`).

```bash
rustup target add wasm32-unknown-unknown
SONARIUM_JAMENDO_CLIENT_ID=<your_client_id> cargo build --release
```

The Jamendo API `client_id` is embedded at build time through the `SONARIUM_JAMENDO_CLIENT_ID` environment variable. You can get one from the [Jamendo developer portal](https://developer.jamendo.com/). Do not commit it to the repository.

Tests (mock host):

```bash
SONARIUM_JAMENDO_CLIENT_ID=test cargo test
```

## Attribution and trademarks

- All content (music, metadata, cover art, lyrics) is provided by **Jamendo** and belongs to its respective artists and rights holders, under the Creative Commons license shown on each track.
- **The "Jamendo" name and the logos included in `assets/` are trademarks and property of Jamendo S.A.** (<https://jamendo.com/>). They are used here only to attribute the source of the content.
- This project is **independent and is not affiliated with, endorsed by, or sponsored by Jamendo** or Sonarium.
- Respect the [Jamendo API terms of use](https://developer.jamendo.com/) and the license of each work, especially regarding commercial use.

## License and disclaimer

The code is provided "as is", without warranty of any kind. Jamendo's logos, trademarks and content are excluded from any license covering the code and keep their original terms.

---

Content provided by Jamendo
