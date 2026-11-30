//! The demo app: what htmx-rust does, in unstyled HTML. The browser suite in
//! `browser-tests` runs against it.

mod application;
mod resources;
mod views;

use std::{env, error::Error, fs};

use axum::{Router, http::header::CONTENT_TYPE, routing::get};
use htmx_rust::Resources;

use application::Application;
use resources::{Catalog, Catalogs, Item, Items, Remove, Site, Tags};

const HTMX_WHERE_PNPM_INSTALLS_IT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/node_modules/htmx.org/dist/htmx.min.js"
);

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let htmx = fs::read_to_string(HTMX_WHERE_PNPM_INSTALLS_IT).map_err(|error| {
        format!("{HTMX_WHERE_PNPM_INSTALLS_IT}: {error}; run `pnpm install` in the demo directory")
    })?;

    let router = Router::new()
        .get::<Site>()?
        .get::<Catalogs>()?
        .post::<Catalogs>()?
        .get::<Catalog>()?
        .get::<Tags>()?
        .get::<Items>()?
        .get::<Item>()?
        .get::<Remove>()?
        .post::<Remove>()?
        .route(
            "/htmx.js",
            get(|| async move { ([(CONTENT_TYPE, "text/javascript")], htmx) }),
        )
        .with_state(Application::default());

    let port = env::var("PORT").unwrap_or_else(|_| "3000".into());
    let listener = tokio::net::TcpListener::bind(format!("127.0.0.1:{port}")).await?;
    println!("http://{}", listener.local_addr()?);
    axum::serve(listener, router).await?;
    Ok(())
}
