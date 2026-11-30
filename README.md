# htmx-rust

Server-rendered Rust web apps with [htmx](https://htmx.org) and [axum](https://github.com/tokio-rs/axum), built on how the web already works: every URL names a resource, the server answers with HTML, and links and forms are the only way to move.

**Status: early. Resources nest to any depth and are answered as whole documents, GET and POST each through a controller and a presenter; a resource's fields are parsed from its URL and printed back as one. The rest of the design is written down, not built.**

A request is answered by four pieces, each with one job:

| Piece | What it does |
|---|---|
| **Resource** | What a URL names: its part of the path, its fields, and the resource it is nested in. |
| **Controller** | Answers one method on a resource: receives the request and calls one use case of the application. The only piece that waits and that can meet a failure. |
| **Presenter** | Turns the use case's result, an error included, into an outcome: a status, a `Location`, and a view when there is something to show. |
| **View** | A value that holds what it draws, and a function that draws it. It knows nothing of the request, the use case or the views around it. |

```rust
use axum::{Router, http::{StatusCode, request::Parts}};
use htmx_rust::{
    Get, Html, NoParent, Outcome, Outlet, PresentGet, Resource, ResourcePath, Resources, View,
};
use maud::{DOCTYPE, html};
use serde::{Deserialize, Serialize};

/// The application. Its use cases know nothing of HTTP.
#[derive(Clone)]
struct App;

impl App {
    async fn catalog_name(&self, catalog_id: u32) -> Option<&'static str> {
        (catalog_id == 7).then_some("Spring teas")
    }

    async fn items(&self, _catalog_id: u32, _named_like: Option<&str>) -> Vec<&'static str> {
        vec!["Sencha", "Darjeeling"]
    }
}

/// The root resource, at `/`. It has no parent and no part of the path.
#[derive(Default, Serialize, Deserialize)]
struct Site;

impl Resource for Site {
    type Parent = NoParent;
}

impl Get for Site {
    type State = App;
    type ReadModel = ();

    async fn get(_: &ResourcePath<Self>, _: &Parts, _: &App) {}
}

impl PresentGet for Site {
    fn present(_: &ResourcePath<Self>, _: (), _nested: bool) -> Outcome {
        // A link is the path of a resource value, so it cannot point at a
        // route that does not exist: this one is `/catalogs/7`.
        Outcome::ok(Document {
            teas: Catalog { catalog_id: 7 }.path(),
        })
    }
}

/// The view of the root resource: the whole document, around its outlet.
struct Document {
    teas: ResourcePath<Catalog>,
}

impl View for Document {
    fn render(&self, outlet: Outlet) -> impl Into<Html> {
        html! {
            (DOCTYPE)
            title { (outlet.title) }
            nav { a href=(self.teas) { "Spring teas" } }
            main id=(outlet.id) { (outlet.content) }
        }
    }
}

/// What `/catalogs/7` names. A resource's fields are what its own part of the
/// URL carries: here the `{catalog_id}` of its part of the path.
#[derive(Serialize, Deserialize)]
struct Catalog {
    catalog_id: u32,
}

impl Resource for Catalog {
    type Parent = Site;
    const PATH: &'static str = "/catalogs/{catalog_id}";
}

/// The controller: it calls the use case and hands on what it answered.
impl Get for Catalog {
    type State = App;
    type ReadModel = Option<&'static str>;

    async fn get(at: &ResourcePath<Self>, _: &Parts, app: &App) -> Option<&'static str> {
        app.catalog_name(at.catalog_id).await
    }
}

/// The presenter: it says what that means for the reader.
impl PresentGet for Catalog {
    fn present(at: &ResourcePath<Self>, name: Option<&'static str>, nested: bool) -> Outcome {
        match name {
            None => Outcome::new(StatusCode::NOT_FOUND).view(NotFound { what: "catalog" }),
            // The request names a resource nested in this one: this view goes around it.
            Some(name) if nested => Outcome::ok(CatalogView { name }),
            // The request names the catalog alone: its items are what to see.
            Some(_) => Outcome::see_other(&at.to(Items { q: None })),
        }
    }
}

struct CatalogView {
    name: &'static str,
}

impl View for CatalogView {
    fn render(&self, outlet: Outlet) -> impl Into<Html> {
        html! {
            h1 { (self.name) }
            section id=(outlet.id) { (outlet.content) }
        }
    }
}

/// A view like any other, which any presenter can choose.
struct NotFound {
    what: &'static str,
}

impl View for NotFound {
    fn title(&self) -> String {
        "Not found".into()
    }

    fn render(&self, _: Outlet) -> impl Into<Html> {
        html! { p { "There is no such " (self.what) "." } }
    }
}

/// What `/catalogs/7/items?q=sen` names, nested in the catalog: a resource
/// names the one it is nested in, and its part of the path follows that one's.
/// It holds nothing of its parent. Any field that is not a parameter of the
/// path is in the query string.
#[derive(Serialize, Deserialize)]
struct Items {
    q: Option<String>,
}

impl Resource for Items {
    type Parent = Catalog;
    const PATH: &'static str = "/items";
}

impl Get for Items {
    type State = App;
    type ReadModel = Vec<&'static str>;

    async fn get(at: &ResourcePath<Self>, _: &Parts, app: &App) -> Vec<&'static str> {
        // The path above this one holds its parent's fields.
        app.items(at.parent().catalog_id, at.q.as_deref()).await
    }
}

impl PresentGet for Items {
    fn present(_: &ResourcePath<Self>, items: Vec<&'static str>, _nested: bool) -> Outcome {
        Outcome::ok(ItemsView { items })
    }
}

struct ItemsView {
    items: Vec<&'static str>,
}

impl View for ItemsView {
    fn title(&self) -> String {
        "Items".into()
    }

    fn render(&self, _: Outlet) -> impl Into<Html> {
        html! { ul { @for item in &self.items { li { (item) } } } }
    }
}

# fn main() -> Result<(), htmx_rust::Misdeclared> {
// Registering a resource that is declared wrongly returns an error.
let router: Router = Router::new()
    .get::<Site>()?
    .get::<Catalog>()?
    .get::<Items>()?
    .with_state(App);

// A path starts at a resource whose ancestors carry nothing (the root resource
// is its `Default`) and goes down from there. It prints as the URL.
let catalog: ResourcePath<Catalog> = Catalog { catalog_id: 7 }.path();
let items: ResourcePath<Items> = catalog.to(Items { q: Some("sen".into()) });
assert_eq!(catalog.to_string(), "/catalogs/7");
assert_eq!(items.to_string(), "/catalogs/7/items?q=sen");
# Ok(())
# }
```

For `GET /catalogs/7/items` the library asks each resource down the path, from the root: `Site`, `Catalog`, `Items`, each through its own controller and presenter, and puts each view in the outlet of the one above. The first outcome that is not `200` with a view is the response: `GET /catalogs/9/items` answers `404` with "There is no such catalog." drawn inside the document, and the items are never asked for. `GET /catalogs/7` answers `303` to `/catalogs/7/items`.

A POST has a controller and a presenter of its own (`Post`, `PresentPost`) on the resource the form posts to. The command runs first. An outcome with nothing to show, such as `303`, is sent as it is; one with a view, such as `409` with the form and its errors, is drawn inside the views of the resources around, which are asked as for a GET.

A resource derives serde's `Serialize` and `Deserialize`: that is how its fields are read from a URL and printed back. A URL that does not parse into the fields, such as `/catalogs/seven`, is answered with `400 Bad Request` and no controller runs.

Nesting is declared, never read from the path, and it is declared between resources: a view knows nothing of it. An outlet's id is made of the names of the resources down to it (`site-outlet`, `site-catalog-outlet`, …): a `-` joins the resources and a `_` joins the words of one resource's name, so no two outlets of a document share one.

A URL is never written by hand. It is a `ResourcePath`: a resource value and, above it, the path of its parent. What the compiler refuses:

- `Items { q: None }.path()`: its parent, `Catalog`, needs a value. Only a resource whose ancestors all derive `Default` starts a path.
- `Site.path().to(Items { q: None })`: `Items` is not nested in `Site`.
- Registering `Items` when `Catalog` has no GET controller and presenter: the page around the items could not be drawn.

What registering a resource refuses with an error, so that the app does not start: a parameter in a resource's `PATH` with no field of that resource, a field named as one of an ancestor's, and a nested resource that adds no part to the path. Every resource on the way down is read from the same URL, so a name is used once on the way: `catalog_id` and `item_id`, not `id` twice.

A resource has one address, its own: a resource nested in another adds a part to the path, and only the root resource, at `/`, has none. What needs no address is not a resource: a view that any presenter can choose, a function that draws markup, or a region.

## REST, as it was meant

REST describes the web of pages, links and forms. htmx-rust holds an app to its constraints, so that refresh, back and forward, sharing a link and caching work without anyone building them.

| REST constraint | In htmx-rust |
|---|---|
| **Stateless**: a request carries all that is needed to understand it | The URL is the state. Nothing about what the browser shows lives in a session or in JavaScript memory. |
| **Identification of resources** | Every resource has its own URL, and a URL always names the same resource, on a click and on a refresh. |
| **Manipulation through representations** | The server sends HTML: the resource itself, ready to show, not data for the browser to assemble. |
| **Self-descriptive messages** | Real status codes. A missing resource is a 404 drawn where the resource would have been. |
| **Hypermedia as the engine of application state** | Plain `<a href>` links and plain forms. A link is the path of a typed resource, never a string put together, so it cannot point at a route that does not exist. |
| **Cache** | One URL can answer with the whole document or with one part of it; every response says so (`Vary`), so caches stay correct. |
| **Code on demand** (optional) | htmx is an enhancement. Every page and action works without JavaScript. |

## Principles

- **URL as state.** A link opens a resource, or one nested inside it, and the address bar always says what is on screen.
- **Convention over configuration.** Sensible defaults first; every one of them can be overridden.
- **The server leads.** The server decides what each response contains; the browser shows it.
- **Unopinionated core.** The core writes no HTML and chooses no styling. [maud](https://maud.lambda.xyz) is supported out of the box and can be switched off.
- **Ready for agents.** Few concepts, one way to do each thing, and mistakes caught by the compiler.

## Demo

[`demo`](demo) is a small app to read and run. htmx 4 comes from the `htmx.org` package, which [pnpm](https://pnpm.io) installs:

```sh
(cd demo && pnpm install)
cargo run --package htmx-rust-demo
```

[`browser-tests`](browser-tests) is a [Playwright](https://playwright.dev) suite that starts the demo and checks it in a real browser, with JavaScript on and off:

```sh
cd browser-tests
pnpm install
pnpm exec playwright install chromium
pnpm test
```

## Documentation

- [Glossary](GLOSSARY.md): the words this project uses.
- [Decisions](docs/adr): why it is built the way it is.

## Planned

- The server sending only the outlet a request names
- Regions: parts of a page refreshed on their own
- File-system routing
- A starter with a layout and base components

## License

Licensed under the [MIT License](LICENSE).
