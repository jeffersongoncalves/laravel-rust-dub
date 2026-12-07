![Laravel Rust Dub](banners/laravel-rust-dub.png)

# Laravel Rust Dub

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-dub?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-dub/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-dub/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-dub/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-dub?style=flat-square)](LICENSE.md)

[Dub.co](https://dub.co/) API client for [Laravel for Rust](https://laravel.com/rust): short links (create, list, info, update, delete, bulk create) and click analytics, by country and by device.

Rust port of [jeffersongoncalves/laravel-dub](https://github.com/jeffersongoncalves/laravel-dub). The PHP package logs and returns `null` on failure and throws only on 429; here every failure is an `Err`, with `DubError::RateLimited { retry_after }` for 429.

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.

## Installation

```toml
[dependencies]
laravel-rust-dub = { git = "https://github.com/jeffersongoncalves/laravel-rust-dub" }
```

```rust
providers.add(laravel_rust_dub::DubServiceProvider);
```

| Env | Default | |
|---|---|---|
| `DUB_API_KEY` | empty | Sent as a bearer token |
| `DUB_API_URL` | `https://api.dub.co` | |
| `DUB_TIMEOUT` | `8` | Seconds |

## Usage

```rust
use laravel::container::Inject;
use laravel_rust_dub::Dub;
use serde_json::json;

async fn share(dub: Inject<Dub>) -> laravel::Result<()> {
    let link = dub
        .create_link(json!({ "url": "https://acme.com/launch", "externalId": "post-42" }))
        .await?;
    let clicks = dub
        .analytics(&[("linkId", link["id"].as_str().unwrap_or_default().into()), ("interval", "30d".into())])
        .await?;
    let by_country = dub.analytics_by_country(&[("interval", "7d".into())]).await?;
    Ok(())
}
```

| Call | Endpoint |
|---|---|
| `create_link(data)`, `bulk_create_links(links)` | `POST /links`, `/links/bulk` |
| `list_links(filters)`, `get_link(filters)` | `GET /links`, `/links/info` |
| `update_link(id, data)`, `delete_link(id)` | `PATCH`/`DELETE /links/{id}` |
| `analytics(filters)`, `analytics_by_country`, `analytics_by_device` | `GET /analytics[/country\|/device]` |

Every call returns the API's JSON as `serde_json::Value`; `get` reaches any other endpoint.

## Errors

`Result<_, DubError>`: `RateLimited { retry_after }` (429, seconds from `Retry-After`, 60 by default), `Api { status, message, body }` with Dub's `error.message`, `Http(..)`.

## Testing

```bash
cargo test
```

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).
