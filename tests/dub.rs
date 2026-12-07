use laravel::config::Env;
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel_rust_dub::{Dub, DubConfig, DubError};
use serde_json::{Value, json};

fn dub() -> Dub {
    Dub::new(DubConfig {
        api_key: "dub_key".into(),
        ..DubConfig::default()
    })
}

fn app() -> Application {
    Application::configure()
        .replace_env(Env::default())
        .create()
}

#[tokio::test]
async fn calls_the_api() {
    app()
        .scope(async || {
            let http = client::fake().with(
                "*",
                json!({ "id": "link_1", "shortLink": "https://dub.sh/x" }),
            );
            let dub = dub();
            let link = dub
                .create_link(json!({ "url": "https://acme.com" }))
                .await?;
            assert_eq!(link["shortLink"], "https://dub.sh/x");
            dub.update_link("link_1", json!({ "archived": true }))
                .await?;
            dub.get_link(&[("domain", "dub.sh".into()), ("key", "x".into())])
                .await?;
            dub.delete_link("link_1").await?;

            let sent = http.sent();
            assert_eq!(sent[0].url(), "https://api.dub.co/links");
            assert_eq!(sent[0].header("authorization"), Some("Bearer dub_key"));
            assert_eq!(sent[1].method(), "PATCH");
            assert_eq!(
                sent[1].json::<Value>().unwrap(),
                json!({ "archived": true })
            );
            assert_eq!(
                sent[2].url(),
                "https://api.dub.co/links/info?domain=dub.sh&key=x"
            );
            assert_eq!(sent[3].method(), "DELETE");
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn errors() {
    app()
        .scope(async || {
            let _http = client::fake()
                .with("*/analytics*", client::response().status(429).header("Retry-After", "12"))
                .with(
                    "*",
                    client::response()
                        .status(422)
                        .json(json!({ "error": { "code": "unprocessable_entity", "message": "Invalid url." } })),
                );
            let dub = dub();
            assert!(matches!(dub.analytics(&[]).await, Err(DubError::RateLimited { retry_after: 12 })));
            match dub.create_link(json!({ "url": "nope" })).await {
                Err(DubError::Api { status, message, .. }) => {
                    assert_eq!((status, message.as_str()), (422, "Invalid url."));
                }
                other => panic!("{other:?}"),
            }
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}
