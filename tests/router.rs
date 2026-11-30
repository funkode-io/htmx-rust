//! Every test builds a router, sends one request and looks only at the
//! response's status, headers and body.

use axum::{
    Router,
    body::Body,
    http::{
        Request, StatusCode,
        header::{CONTENT_TYPE, LOCATION},
        request::Parts,
    },
    response::Response,
    routing::get,
};
use htmx_rust::{
    Get, Html, Misdeclared, NoParent, Outcome, Outlet, Post, PresentGet, PresentPost, Resource,
    ResourcePath, Resources, View,
};
use http_body_util::BodyExt;
use serde::{Deserialize, Serialize};
use tower::ServiceExt;

#[derive(Clone, Copy)]
struct App {
    name: &'static str,
}

/// A resource that draws whatever the test's resource says.
struct Drawn {
    title: &'static str,
    draw: Box<dyn Fn(Outlet) -> Html + Send>,
}

impl View for Drawn {
    fn title(&self) -> String {
        self.title.into()
    }

    fn render(&self, outlet: Outlet) -> impl Into<Html> {
        (self.draw)(outlet)
    }
}

/// Gives a resource a GET controller that reads nothing but the app's state,
/// and a presenter that answers `200` with a resource drawn as the block says,
/// from the resource's path, the state and the outlet.
macro_rules! shows {
    ($resource:ty, $title:expr, |$at:ident, $app:ident, $outlet:ident| $draw:block) => {
        impl Get for $resource {
            type State = App;
            type ReadModel = App;

            async fn get(_: &ResourcePath<Self>, _: &Parts, app: &App) -> App {
                *app
            }
        }

        impl PresentGet for $resource {
            fn present(at: &ResourcePath<Self>, $app: App, _: bool) -> Outcome {
                let at = at.clone();
                Outcome::ok(Drawn {
                    title: $title,
                    draw: Box::new(move |$outlet: Outlet| {
                        let $at = &at;
                        Html::from($draw)
                    }),
                })
            }
        }
    };
}

#[derive(Default, Serialize, Deserialize)]
struct Document;

impl Resource for Document {
    type Parent = NoParent;
}

shows!(Document, "", |_at, app, outlet| {
    Html::trusted(format!(
        "<title>{} - {}</title><main id=\"{}\">{}</main>",
        outlet.title,
        app.name,
        outlet.id,
        outlet.content.as_str()
    ))
});

#[derive(Serialize, Deserialize)]
struct Catalogs;

impl Resource for Catalogs {
    type Parent = Document;
    const PATH: &'static str = "/catalogs";
}

shows!(Catalogs, "Catalogs", |_at, app, outlet| {
    Html::trusted(format!(
        "<h1>Catalogs of {}</h1><div id=\"{}\">{}</div>",
        app.name,
        outlet.id,
        outlet.content.as_str()
    ))
});

/// A resource nested in [`Catalogs`].
#[derive(Serialize, Deserialize)]
struct Archived;

impl Resource for Archived {
    type Parent = Catalogs;
    const PATH: &'static str = "/archived";
}

shows!(Archived, "Archived catalogs", |_at, _app, _outlet| {
    Html::trusted("<p>None archived</p>")
});

/// A resource whose URL carries its fields: two in the path, the others in the
/// query string. It shows itself as a link to itself.
#[derive(Debug, Serialize, Deserialize)]
struct Entry {
    shelf: u32,
    name: String,
    #[serde(default)]
    q: String,
    page: Option<u32>,
    #[serde(default)]
    tag: Vec<String>,
}

impl Resource for Entry {
    type Parent = Document;
    const PATH: &'static str = "/shelves/{shelf}/entries/{name}";
}

shows!(Entry, "Entry", |at, _app, _outlet| {
    Html::trusted(format!("<a href=\"{at}\">{:?}</a>", **at))
});

/// One catalog, nested in the root resource beside [`Catalogs`], although its path
/// extends that one's. Besides its parameter it has a field in the query string.
#[derive(Serialize, Deserialize)]
struct Catalog {
    catalog: u32,
    page: Option<u32>,
}

impl Resource for Catalog {
    type Parent = Document;
    const PATH: &'static str = "/catalogs/{catalog}";
}

shows!(Catalog, "Catalog", |at, _app, outlet| {
    Html::trusted(format!(
        "<h2>Catalog {}</h2><section id=\"{}\">{}</section>",
        at.catalog,
        outlet.id,
        outlet.content.as_str()
    ))
});

/// A resource nested in [`Catalog`], at depth two, which holds nothing of it: only
/// a field of its own, which a URL must carry. It shows a link to itself, one
/// to the resource beside it and one to a resource nested in it, all from the path it
/// is shown at.
#[derive(Serialize, Deserialize)]
struct Notes {
    sort: String,
}

impl Resource for Notes {
    type Parent = Catalog;
    const PATH: &'static str = "/notes";
}

shows!(Notes, "Notes", |at, _app, outlet| {
    let note = Note {
        note: "first draft".into(),
        rev: None,
    };
    Html::trusted(format!(
        "<a href=\"{at}\">Notes of {} by {}</a><a href=\"{}\">Labels</a>\
             <a href=\"{}\">First draft</a><div id=\"{}\">{}</div>",
        at.parent().catalog,
        at.sort,
        at.parent().to(Labels),
        at.to(note),
        outlet.id,
        outlet.content.as_str()
    ))
});

/// A resource nested in [`Notes`], at depth three, with a parameter and a field of
/// the query string of its own. It shows itself as a link to itself.
#[derive(Debug, Serialize, Deserialize)]
struct Note {
    note: String,
    rev: Option<u32>,
}

impl Resource for Note {
    type Parent = Notes;
    const PATH: &'static str = "/{note}";
}

shows!(Note, "Note", |at, _app, _outlet| {
    Html::trusted(format!(
        "<a href=\"{at}\">{:?} of catalog {}</a>",
        **at,
        at.parent().parent().catalog
    ))
});

/// A resource nested in [`Catalog`] beside [`Notes`], with no field at all.
#[derive(Serialize, Deserialize)]
struct Labels;

impl Resource for Labels {
    type Parent = Catalog;
    const PATH: &'static str = "/labels";
}

shows!(Labels, "Labels", |at, _app, _outlet| {
    let Catalog { catalog, page } = **at.parent();
    Html::trusted(format!("<p>Labels of {catalog}, page {page:?}</p>"))
});

/// A resource nested in [`Catalog`] with no part of the path of its own: its
/// address would be the catalog's.
#[derive(Serialize, Deserialize)]
struct Tabs;

impl Resource for Tabs {
    type Parent = Catalog;
}

shows!(Tabs, "", |_at, _app, outlet| { outlet.content });

/// One catalog again, at the path of [`Catalog`], but nested in [`Catalogs`].
#[derive(Serialize, Deserialize)]
struct Listed {
    catalog: u32,
}

impl Resource for Listed {
    type Parent = Catalogs;
    const PATH: &'static str = "/{catalog}";
}

shows!(Listed, "Catalog", |at, _app, _outlet| {
    Html::trusted(format!("<h2>Catalog {}</h2>", at.catalog))
});

/// A resource nested in the root resource, which shows itself as a link to itself.
#[derive(Serialize, Deserialize)]
struct Activity;

impl Resource for Activity {
    type Parent = Document;
    const PATH: &'static str = "/activity";
}

shows!(Activity, "Activity", |at, _app, _outlet| {
    Html::trusted(format!("<a href=\"{at}\">Activity</a>"))
});

/// A resource nested in the root resource whose part of the path starts with no `/`.
#[derive(Serialize, Deserialize)]
struct Recent;

impl Resource for Recent {
    type Parent = Document;
    const PATH: &'static str = "recent";
}

shows!(Recent, "", |at, _app, _outlet| {
    Html::trusted(format!("<a href=\"{at}\">Recent</a>"))
});

/// A resource that links to others, each from a value: one nested in the root
/// resource, which the link does not name, and one further down, reached from its
/// parent's path.
#[derive(Serialize, Deserialize)]
struct Featured;

impl Resource for Featured {
    type Parent = Document;
    const PATH: &'static str = "/featured";
}

shows!(Featured, "", |_at, _app, _outlet| {
    let entry = Entry {
        shelf: 7,
        name: "red & white/rosé".into(),
        q: "a+b c?".into(),
        page: Some(2),
        tag: vec!["red".into(), "dry".into()],
    };
    let catalog = Catalog {
        catalog: 7,
        page: Some(2),
    };
    let note = Note {
        note: "a/b c".into(),
        rev: Some(3),
    };
    let notes = catalog.path().to(Notes { sort: "new".into() });
    Html::trusted(format!(
        "<a href=\"{}\">Featured</a><a href=\"{}\">Its note</a>",
        entry.path(),
        notes.to(note)
    ))
});

/// A resource whose path has a parameter that no field fills.
#[derive(Serialize, Deserialize)]
struct Unfilled;

impl Resource for Unfilled {
    type Parent = Document;
    const PATH: &'static str = "/unfilled/{id}";
}

shows!(Unfilled, "", |_at, _app, _outlet| { Html::default() });

/// A sound resource nested in [`Unfilled`].
#[derive(Serialize, Deserialize)]
struct InUnfilled;

impl Resource for InUnfilled {
    type Parent = Unfilled;
    const PATH: &'static str = "/inside";
}

shows!(InUnfilled, "", |_at, _app, _outlet| { Html::default() });

/// A resource nested in [`Catalog`] whose part of the path names a parameter that
/// only its parent has a field for.
#[derive(Serialize, Deserialize)]
struct Borrowed;

impl Resource for Borrowed {
    type Parent = Catalog;
    const PATH: &'static str = "/copies/{catalog}";
}

shows!(Borrowed, "", |_at, _app, _outlet| { Html::default() });

/// A resource nested in [`Catalog`] that holds its parent's parameter again.
#[derive(Serialize, Deserialize)]
struct Repeated {
    catalog: u32,
}

impl Resource for Repeated {
    type Parent = Catalog;
    const PATH: &'static str = "/repeated";
}

shows!(Repeated, "", |_at, _app, _outlet| { Html::default() });

/// A resource nested in [`Notes`] with a field of the query string named as one of
/// [`Catalog`], two resources above it.
#[derive(Serialize, Deserialize)]
struct Paged {
    page: Option<u32>,
}

impl Resource for Paged {
    type Parent = Notes;
    const PATH: &'static str = "/paged";
}

shows!(Paged, "", |_at, _app, _outlet| { Html::default() });

/// A second resource that claims the path of [`Catalogs`].
#[derive(Serialize, Deserialize)]
struct AlsoCatalogs;

impl Resource for AlsoCatalogs {
    type Parent = Document;
    const PATH: &'static str = "/catalogs";
}

shows!(AlsoCatalogs, "", |_at, _app, _outlet| { Html::default() });

/// Why a resource is not registered.
fn why_refused<R>() -> Misdeclared
where
    R: PresentGet<State = App>,
    R::Parent: htmx_rust::Around<App>,
{
    match Router::<App>::new().get::<R>() {
        Err(misdeclared) => misdeclared,
        Ok(_) => panic!("{} is registered", std::any::type_name::<R>()),
    }
}

fn router() -> Router {
    Router::new()
        .get::<Catalogs>()
        .unwrap()
        .get::<Archived>()
        .unwrap()
        .get::<Catalog>()
        .unwrap()
        .get::<Notes>()
        .unwrap()
        .get::<Note>()
        .unwrap()
        .get::<Labels>()
        .unwrap()
        .get::<Activity>()
        .unwrap()
        .get::<Recent>()
        .unwrap()
        .get::<Entry>()
        .unwrap()
        .get::<Featured>()
        .unwrap()
        .route("/health", get(|| async { "ok" }))
        .with_state(App { name: "Loom" })
}

async fn get_path(router: Router, path: &str) -> Response {
    let request = Request::get(path).body(Body::empty()).unwrap();
    router.oneshot(request).await.unwrap()
}

async fn body(response: Response) -> String {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    String::from_utf8(bytes.to_vec()).unwrap()
}

#[tokio::test]
async fn a_resource_answers_at_its_path_inside_the_root_resource() {
    let response = get_path(router(), "/catalogs").await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[CONTENT_TYPE], "text/html; charset=utf-8");
    assert_eq!(
        body(response).await,
        "<title>Catalogs - Loom</title><main id=\"document-outlet\">\
         <h1>Catalogs of Loom</h1><div id=\"document-catalogs-outlet\"></div></main>"
    );
}

#[tokio::test]
async fn a_nested_resource_answers_at_its_ancestors_path_and_its_own_inside_them() {
    let response = get_path(router(), "/catalogs/archived").await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        body(response).await,
        "<title>Archived catalogs - Loom</title><main id=\"document-outlet\">\
         <h1>Catalogs of Loom</h1><div id=\"document-catalogs-outlet\"><p>None archived</p></div></main>"
    );
}

/// What [`Notes`] shows of itself in catalog 7, page 2, sorted by the newest.
const NOTES: &str = "<a href=\"/catalogs/7/notes?page=2&sort=new\">Notes of 7 by new</a>\
    <a href=\"/catalogs/7/labels?page=2\">Labels</a>\
    <a href=\"/catalogs/7/notes/first%20draft?page=2&sort=new\">First draft</a>";

#[tokio::test]
async fn a_resource_nested_in_one_with_a_parameter_answers_inside_it_at_depth_two() {
    let response = get_path(router(), "/catalogs/7/notes?sort=new&page=2").await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        body(response).await,
        format!(
            "<title>Notes - Loom</title><main id=\"document-outlet\">\
             <h2>Catalog 7</h2><section id=\"document-catalog-outlet\">\
             {NOTES}<div id=\"document-catalog-notes-outlet\"></div>\
             </section></main>"
        )
    );
}

#[tokio::test]
async fn a_resource_at_depth_three_answers_inside_every_ancestor_with_their_values() {
    let url = "/catalogs/7/notes/first%20draft?rev=3&sort=new&page=2";

    let response = get_path(router(), url).await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        body(response).await,
        format!(
            "<title>Note - Loom</title><main id=\"document-outlet\">\
             <h2>Catalog 7</h2><section id=\"document-catalog-outlet\">\
             {NOTES}<div id=\"document-catalog-notes-outlet\">\
             <a href=\"/catalogs/7/notes/first%20draft?page=2&sort=new&rev=3\">\
             Note {{ note: \"first draft\", rev: Some(3) }} of catalog 7</a>\
             </div></section></main>"
        )
    );
}

/// Every `href` in `html`, in the order they are in.
fn links(html: &str) -> Vec<&str> {
    let links = html.split("<a href=\"").skip(1);
    links.map(|rest| rest.split_once('"').unwrap().0).collect()
}

/// The `href` of the link in `html` that reads `text`.
fn link<'a>(html: &'a str, text: &str) -> &'a str {
    let (before, _) = html.split_once(&format!("\">{text}</a>")).unwrap();
    before.rsplit_once("<a href=\"").unwrap().1
}

#[tokio::test]
async fn a_nested_resource_prints_the_path_it_is_shown_at_which_answers_with_the_same_resource() {
    // The parents' values are in each: a parameter and a field of the query
    // string of `Catalog`, and the field `Notes` cannot be read without.
    for (url, own) in [
        ("/catalogs/7/notes?sort=new&page=2", 0),
        ("/catalogs/7/notes/a%2Fb%20c?rev=3&sort=new&page=2", 3),
    ] {
        let shown = body(get_path(router(), url).await).await;
        let printed = links(&shown)[own];
        // Not the URL as it was asked for: the one the path prints, in which
        // the fields follow the resources from the root resource down.
        assert_ne!(printed, url);

        let response = get_path(router(), printed).await;

        assert_eq!(response.status(), StatusCode::OK, "{printed}");
        assert_eq!(body(response).await, shown);
    }
}

#[tokio::test]
async fn a_resource_links_to_the_one_beside_it_through_its_parents_path() {
    let notes = body(get_path(router(), "/catalogs/7/notes?sort=new&page=2").await).await;
    let labels = link(&notes, "Labels");
    // The parent's fields go along; those of the resource that printed it do not.
    assert_eq!(labels, "/catalogs/7/labels?page=2");

    let response = get_path(router(), labels).await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        body(response).await,
        "<title>Labels - Loom</title><main id=\"document-outlet\">\
         <h2>Catalog 7</h2><section id=\"document-catalog-outlet\">\
         <p>Labels of 7, page Some(2)</p></section></main>"
    );
}

#[tokio::test]
async fn a_resource_links_to_one_nested_in_it_from_its_own_path() {
    let notes = body(get_path(router(), "/catalogs/7/notes?sort=old").await).await;
    let note = link(&notes, "First draft");
    assert_eq!(note, "/catalogs/7/notes/first%20draft?sort=old");

    let response = get_path(router(), note).await;

    assert_eq!(response.status(), StatusCode::OK);
    let note = body(response).await;
    assert!(
        note.contains("Notes of 7 by old</a>")
            && note.contains("Note { note: \"first draft\", rev: None } of catalog 7</a>"),
        "{note}"
    );
}

#[tokio::test]
async fn a_path_started_from_a_value_goes_down_to_a_resource_three_deep() {
    let featured = body(get_path(router(), "/featured").await).await;
    let note = link(&featured, "Its note");
    assert_eq!(note, "/catalogs/7/notes/a%2Fb%20c?page=2&sort=new&rev=3");

    let response = get_path(router(), note).await;

    assert_eq!(response.status(), StatusCode::OK);
    assert!(
        body(response)
            .await
            .contains("Note { note: \"a/b c\", rev: Some(3) } of catalog 7</a>")
    );
}

#[test]
fn a_nested_resource_with_no_part_of_the_path_is_refused_when_registered() {
    assert_eq!(
        why_refused::<Tabs>(),
        Misdeclared::NoPartOfThePath {
            resource: "router::Tabs"
        }
    );
}

/// The ids of the outlets in `html`, outermost first.
fn outlets(html: &str) -> Vec<&str> {
    let ids = html.split(" id=\"").skip(1);
    ids.map(|rest| rest.split_once('"').unwrap().0).collect()
}

#[derive(Serialize, Deserialize)]
struct Item;

impl Resource for Item {
    type Parent = Catalog;
    const PATH: &'static str = "/item";
}

shows!(Item, "", |_at, _app, _outlet| { Html::trusted("") });

#[derive(Serialize, Deserialize)]
struct CatalogItem;

impl Resource for CatalogItem {
    type Parent = Document;
    const PATH: &'static str = "/catalog-item";
}

shows!(CatalogItem, "", |_at, _app, _outlet| { Html::trusted("") });

#[test]
fn a_resource_named_with_two_words_and_two_nested_resources_named_with_one_each_have_different_outlet_ids()
 {
    let item_in_catalog = Catalog {
        catalog: 7,
        page: None,
    }
    .path()
    .to(Item)
    .outlet();
    let catalog_item = CatalogItem.path().outlet();

    assert_eq!(item_in_catalog, "document-catalog-item-outlet");
    assert_eq!(catalog_item, "document-catalog_item-outlet");
}

#[tokio::test]
async fn an_outlets_id_is_the_names_of_the_resources_down_to_it() {
    let catalogs = body(get_path(router(), "/catalogs/archived").await).await;
    let notes = body(get_path(router(), "/catalogs/7/notes/first?sort=new").await).await;

    assert_eq!(
        outlets(&catalogs),
        ["document-outlet", "document-catalogs-outlet"]
    );
    assert_eq!(
        outlets(&notes),
        [
            "document-outlet",
            "document-catalog-outlet",
            "document-catalog-notes-outlet"
        ]
    );
}

#[tokio::test]
async fn a_path_that_extends_anothers_is_nested_in_it_only_when_declared_so() {
    let beside = Router::new()
        .get::<Catalogs>()
        .unwrap()
        .get::<Catalog>()
        .unwrap();
    let inside = Router::new()
        .get::<Catalogs>()
        .unwrap()
        .get::<Listed>()
        .unwrap();
    let app = App { name: "Loom" };

    let beside = get_path(beside.with_state(app), "/catalogs/7").await;
    let inside = get_path(inside.with_state(app), "/catalogs/7").await;

    assert_eq!(
        body(beside).await,
        "<title>Catalog - Loom</title><main id=\"document-outlet\">\
         <h2>Catalog 7</h2><section id=\"document-catalog-outlet\"></section></main>"
    );
    assert_eq!(
        body(inside).await,
        "<title>Catalog - Loom</title><main id=\"document-outlet\">\
         <h1>Catalogs of Loom</h1><div id=\"document-catalogs-outlet\"><h2>Catalog 7</h2></div></main>"
    );
}

#[tokio::test]
async fn the_roots_slash_is_kept_when_the_next_part_starts_with_none() {
    let response = get_path(router(), "/recent").await;

    assert_eq!(response.status(), StatusCode::OK);
    assert!(
        body(response)
            .await
            .contains("<a href=\"/recent\">Recent</a>")
    );
}

#[tokio::test]
async fn a_resource_nested_in_the_root_resource_is_not_served_behind_two_slashes() {
    let response = get_path(router(), "/activity").await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        body(response).await,
        "<title>Activity - Loom</title><main id=\"document-outlet\">\
         <a href=\"/activity\">Activity</a></main>"
    );
}

#[tokio::test]
async fn the_root_resource_on_its_own_is_served_at_the_root_path() {
    let router = Router::new().get::<Document>().unwrap();

    let response = get_path(router.with_state(App { name: "Loom" }), "/").await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        body(response).await,
        "<title> - Loom</title><main id=\"document-outlet\"></main>"
    );
}

#[tokio::test]
async fn path_parameters_and_the_query_string_are_parsed_into_the_resources_fields() {
    let response = get_path(router(), "/shelves/7/entries/tea?page=2&q=green%20leaf").await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        body(response).await,
        "<title>Entry - Loom</title><main id=\"document-outlet\">\
         <a href=\"/shelves/7/entries/tea?q=green+leaf&page=2\">\
         Entry { shelf: 7, name: \"tea\", q: \"green leaf\", page: Some(2), tag: [] }</a></main>"
    );
}

#[tokio::test]
async fn a_field_the_url_leaves_out_takes_its_default() {
    let response = get_path(router(), "/shelves/7/entries/tea").await;

    assert_eq!(response.status(), StatusCode::OK);
    assert!(body(response).await.contains(
        "<a href=\"/shelves/7/entries/tea?q=\">\
             Entry { shelf: 7, name: \"tea\", q: \"\", page: None, tag: [] }</a>"
    ));
}

#[tokio::test]
async fn a_link_rendered_from_a_resource_value_requested_back_answers_with_that_resource() {
    let featured = body(get_path(router(), "/featured").await).await;
    let url = link(&featured, "Featured");
    assert_eq!(
        url,
        "/shelves/7/entries/red%20%26%20white%2Fros%C3%A9?q=a%2Bb+c%3F&page=2&tag=red&tag=dry"
    );

    let response = get_path(router(), url).await;

    assert_eq!(response.status(), StatusCode::OK);
    let entry = body(response).await;
    assert!(entry.contains(
        "Entry { shelf: 7, name: \"red & white/rosé\", q: \"a+b c?\", page: Some(2), tag: [\"red\", \"dry\"] }"
    ));
    // The resource the URL was parsed into prints the URL it came from.
    assert_eq!(links(&entry), [url]);
}

#[tokio::test]
async fn a_resource_with_no_fields_answers_whatever_the_query_string() {
    let response = get_path(router(), "/catalogs?utm_source=mail").await;

    assert_eq!(response.status(), StatusCode::OK);
}

/// A client error, and nothing of any resource in the body.
async fn assert_rejected(path: &str) {
    let response = get_path(router(), path).await;

    assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{path}");
    assert_eq!(
        response.headers()[CONTENT_TYPE],
        "text/plain; charset=utf-8"
    );
    let body = body(response).await;
    assert!(!body.contains("Loom") && !body.contains("<"), "{body}");
}

#[tokio::test]
async fn a_path_parameter_that_does_not_parse_is_rejected_and_no_resource_runs() {
    assert_rejected("/shelves/seven/entries/tea").await;
}

#[tokio::test]
async fn a_query_string_that_does_not_parse_is_rejected_and_no_resource_runs() {
    assert_rejected("/shelves/7/entries/tea?page=two").await;
}

#[tokio::test]
async fn a_url_an_ancestor_cannot_be_read_from_is_rejected_and_no_resource_runs() {
    // `Notes`, two resources above the one the path names, has no `sort`.
    assert_rejected("/catalogs/7/notes/first").await;
    // The parameter of `Catalog`, the parent of the resource the path names.
    assert_rejected("/catalogs/seven/labels").await;
}

#[tokio::test]
async fn a_query_string_that_repeats_a_path_parameter_is_rejected() {
    assert_rejected("/shelves/7/entries/tea?shelf=8").await;
}

#[test]
fn a_path_parameter_without_a_field_is_refused_when_registered() {
    assert_eq!(
        why_refused::<Unfilled>(),
        Misdeclared::ParameterWithoutField {
            resource: "router::Unfilled",
            parameter: "id".into()
        }
    );
}

#[test]
fn an_ancestor_is_checked_when_a_resource_nested_in_it_is_registered() {
    assert_eq!(
        why_refused::<InUnfilled>(),
        Misdeclared::ParameterWithoutField {
            resource: "router::Unfilled",
            parameter: "id".into()
        }
    );
}

#[test]
fn a_parameter_is_filled_by_a_field_of_its_own_resource_not_of_an_ancestor() {
    assert_eq!(
        why_refused::<Borrowed>(),
        Misdeclared::ParameterWithoutField {
            resource: "router::Borrowed",
            parameter: "catalog".into()
        }
    );
}

#[test]
fn a_field_named_as_its_parents_parameter_is_refused_when_registered() {
    assert_eq!(
        why_refused::<Repeated>(),
        Misdeclared::FieldNamedTwice {
            resource: "router::Repeated",
            ancestor: "router::Catalog",
            field: "catalog"
        }
    );
}

#[test]
fn a_field_named_as_one_of_an_ancestors_query_string_is_refused_when_registered() {
    assert_eq!(
        why_refused::<Paged>(),
        Misdeclared::FieldNamedTwice {
            resource: "router::Paged",
            ancestor: "router::Catalog",
            field: "page"
        }
    );
}

#[tokio::test]
async fn ordinary_routes_answer_beside_resources() {
    let response = get_path(router(), "/health").await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body(response).await, "ok");
}

#[tokio::test]
async fn a_path_no_resource_claims_is_not_found() {
    let response = get_path(router(), "/nothing").await;

    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

/// axum refuses the route, and it does so by panicking.
#[test]
#[should_panic(expected = "/catalogs")]
fn two_resources_on_one_path_are_refused_by_axum() {
    let _: Router<App> = Router::new()
        .get::<Catalogs>()
        .unwrap()
        .get::<AlsoCatalogs>()
        .unwrap();
}

#[cfg(feature = "maud")]
mod with_maud {
    use maud::html;

    use super::*;

    #[derive(Default, Serialize, Deserialize)]
    struct MaudDocument;

    impl Resource for MaudDocument {
        type Parent = NoParent;
    }

    #[derive(Serialize, Deserialize)]
    struct Search {
        q: String,
    }

    impl Resource for Search {
        type Parent = MaudDocument;
        const PATH: &'static str = "search";
    }

    struct Welcome {
        app: &'static str,
        search: ResourcePath<Search>,
    }

    impl View for Welcome {
        fn title(&self) -> String {
            "Home".into()
        }

        fn render(&self, outlet: Outlet) -> impl Into<Html> {
            html! {
                title { (outlet.title) }
                main id=(outlet.id) {
                    h1 { "Welcome to " (self.app) }
                    a href=(self.search) { "Search" }
                    (outlet.content)
                }
            }
        }
    }

    impl Get for MaudDocument {
        type State = App;
        type ReadModel = App;

        async fn get(_: &ResourcePath<Self>, _: &Parts, app: &App) -> App {
            *app
        }
    }

    impl PresentGet for MaudDocument {
        fn present(at: &ResourcePath<Self>, app: App, _: bool) -> Outcome {
            Outcome::ok(Welcome {
                app: app.name,
                search: at.to(Search { q: "a&b".into() }),
            })
        }
    }

    #[tokio::test]
    async fn maud_markup_becomes_html_and_holds_an_outlet_and_a_path() {
        let router = Router::new()
            .get::<MaudDocument>()
            .unwrap()
            .with_state(App { name: "<Loom>" });

        let response = get_path(router, "/").await;

        assert_eq!(
            body(response).await,
            "<title>Home</title><main id=\"maud_document-outlet\"><h1>Welcome to &lt;Loom&gt;</h1>\
             <a href=\"/search?q=a%26b\">Search</a></main>"
        );
    }
}

/// A resource whose part of the path ends in a parameter, and one nested in it.
#[derive(Serialize, Deserialize)]
struct Shelf {
    shelf: String,
}

impl Resource for Shelf {
    type Parent = Document;
    const PATH: &'static str = "/shelves/{shelf}";
}

shows!(Shelf, "", |at, _app, outlet| {
    Html::trusted(format!("Shelf {:?}[{}]", at.shelf, outlet.content.as_str()))
});

#[derive(Serialize, Deserialize)]
struct Books;

impl Resource for Books {
    type Parent = Shelf;
    const PATH: &'static str = "/books";
}

shows!(Books, "", |_at, _app, _outlet| { Html::trusted("Books") });

fn shelves() -> Router {
    Router::new()
        .get::<Shelf>()
        .unwrap()
        .get::<Books>()
        .unwrap()
        .with_state(App { name: "Loom" })
}

#[tokio::test]
async fn a_path_whose_parameter_is_empty_is_answered_with_the_resource_it_names() {
    let router = shelves;
    let books = |shelf: &str| {
        Shelf {
            shelf: shelf.into(),
        }
        .path()
        .to(Books)
        .to_string()
    };

    let named = get_path(router(), &books("top")).await;
    assert!(body(named).await.contains("Shelf \"top\"[Books]"));

    // The route with an empty parameter, not `/shelves/books`, which is the
    // shelf named "books".
    assert_eq!(books(""), "/shelves//books");
    let empty = get_path(router(), &books("")).await;
    assert!(body(empty).await.contains("Shelf \"\"[Books]"));
}

/// A resource that hides the names of its fields from the startup checks.
#[derive(Serialize, Deserialize)]
struct Flattened {
    #[serde(flatten)]
    entry: Shelf,
}

impl Resource for Flattened {
    type Parent = Document;
    const PATH: &'static str = "/flattened";
}

shows!(Flattened, "", |_at, _app, _outlet| { Html::default() });

#[test]
fn a_resource_with_a_flattened_field_is_refused_when_registered() {
    assert_eq!(
        why_refused::<Flattened>(),
        Misdeclared::FieldsNotNamed {
            resource: "router::Flattened"
        }
    );
}

/// How a request is answered: controllers, presenters and the views they
/// choose, on a small library of shelves.
mod flow {
    use std::sync::{Arc, Mutex};

    use super::*;

    /// The app's state: the one shelf it has, and the controllers that ran, in
    /// order.
    #[derive(Clone, Default)]
    struct Library {
        ran: Arc<Mutex<Vec<&'static str>>>,
    }

    impl Library {
        fn shelf_name(&self, shelf: u32) -> Option<&'static str> {
            (shelf == 1).then_some("Poetry")
        }

        fn note(&self, controller: &'static str) {
            self.ran.lock().unwrap().push(controller);
        }

        fn ran(&self) -> Vec<&'static str> {
            self.ran.lock().unwrap().clone()
        }
    }

    /// A view that draws its text and, after it, its outlet.
    struct Shown {
        title: &'static str,
        text: String,
    }

    impl View for Shown {
        fn title(&self) -> String {
            self.title.into()
        }

        fn render(&self, outlet: Outlet) -> impl Into<Html> {
            Html::trusted(format!(
                "{}<div id=\"{}\">{}</div>",
                self.text,
                outlet.id,
                outlet.content.as_str()
            ))
        }
    }

    fn shown(title: &'static str, text: impl Into<String>) -> Shown {
        Shown {
            title,
            text: text.into(),
        }
    }

    #[derive(Default, Serialize, Deserialize)]
    struct Site;

    impl Resource for Site {
        type Parent = NoParent;
    }

    impl Get for Site {
        type State = Library;
        type ReadModel = ();

        async fn get(_: &ResourcePath<Self>, _: &Parts, library: &Library) {
            library.note("site");
        }
    }

    struct SiteView {
        welcomes: bool,
    }

    impl View for SiteView {
        fn title(&self) -> String {
            "Welcome".into()
        }

        fn render(&self, outlet: Outlet) -> impl Into<Html> {
            Html::trusted(format!(
                "<title>{}</title>{}<main id=\"{}\">{}</main>",
                outlet.title,
                if self.welcomes {
                    "<h1>Welcome</h1>"
                } else {
                    ""
                },
                outlet.id,
                outlet.content.as_str()
            ))
        }
    }

    impl PresentGet for Site {
        fn present(_: &ResourcePath<Self>, _: (), nested: bool) -> Outcome {
            Outcome::ok(SiteView { welcomes: !nested })
        }
    }

    #[derive(Serialize, Deserialize)]
    struct Shelf {
        shelf: u32,
    }

    impl Resource for Shelf {
        type Parent = Site;
        const PATH: &'static str = "/shelves/{shelf}";
    }

    impl Get for Shelf {
        type State = Library;
        type ReadModel = Option<&'static str>;

        async fn get(
            at: &ResourcePath<Self>,
            _: &Parts,
            library: &Library,
        ) -> Option<&'static str> {
            library.note("shelf");
            library.shelf_name(at.shelf)
        }
    }

    impl PresentGet for Shelf {
        fn present(at: &ResourcePath<Self>, name: Option<&'static str>, nested: bool) -> Outcome {
            match name {
                None => {
                    Outcome::new(StatusCode::NOT_FOUND).view(shown("No shelf", "No such shelf"))
                }
                Some(name) if nested => Outcome::ok(shown("Shelf", format!("Shelf {name}"))),
                Some(_) => Outcome::see_other(&at.to(Books)),
            }
        }
    }

    #[derive(Serialize, Deserialize)]
    struct Books;

    impl Resource for Books {
        type Parent = Shelf;
        const PATH: &'static str = "/books";
    }

    impl Get for Books {
        type State = Library;
        type ReadModel = ();

        async fn get(_: &ResourcePath<Self>, _: &Parts, library: &Library) {
            library.note("books");
        }
    }

    impl PresentGet for Books {
        fn present(_: &ResourcePath<Self>, _: (), _: bool) -> Outcome {
            Outcome::ok(shown("Books", "Books"))
        }
    }

    /// The form that renames a shelf, at an address of its own, which it posts
    /// to.
    #[derive(Serialize, Deserialize)]
    struct Rename;

    impl Resource for Rename {
        type Parent = Shelf;
        const PATH: &'static str = "/rename";
    }

    #[derive(Deserialize)]
    struct NewName {
        name: String,
    }

    struct NameTaken(String);

    fn rename_form(name: &str, error: &str) -> Shown {
        shown("Rename", format!("<form>{name}{error}</form>"))
    }

    impl Get for Rename {
        type State = Library;
        type ReadModel = ();

        async fn get(_: &ResourcePath<Self>, _: &Parts, library: &Library) {
            library.note("rename form");
        }
    }

    impl PresentGet for Rename {
        fn present(_: &ResourcePath<Self>, _: (), _: bool) -> Outcome {
            Outcome::ok(rename_form("", ""))
        }
    }

    impl Post for Rename {
        type State = Library;
        type Body = NewName;
        type CommandResult = Result<(), NameTaken>;

        async fn post(
            _: &ResourcePath<Self>,
            new: NewName,
            _: &Parts,
            library: &Library,
        ) -> Result<(), NameTaken> {
            library.note("rename");
            match new.name.as_str() {
                "Prose" => Err(NameTaken(new.name)),
                _ => Ok(()),
            }
        }
    }

    impl PresentPost for Rename {
        fn present(at: &ResourcePath<Self>, renamed: Result<(), NameTaken>) -> Outcome {
            match renamed {
                Ok(()) => Outcome::see_other(at.parent()),
                Err(NameTaken(name)) => {
                    Outcome::new(StatusCode::CONFLICT).view(rename_form(&name, " is taken"))
                }
            }
        }
    }

    /// The shelves, which a POST adds one to.
    #[derive(Default, Serialize, Deserialize)]
    struct Shelves;

    impl Resource for Shelves {
        type Parent = Site;
        const PATH: &'static str = "/shelves";
    }

    impl Get for Shelves {
        type State = Library;
        type ReadModel = ();

        async fn get(_: &ResourcePath<Self>, _: &Parts, library: &Library) {
            library.note("shelves");
        }
    }

    impl PresentGet for Shelves {
        fn present(_: &ResourcePath<Self>, _: (), _: bool) -> Outcome {
            Outcome::ok(shown("Shelves", "Shelves"))
        }
    }

    impl Post for Shelves {
        type State = Library;
        type Body = ();
        type CommandResult = u32;

        async fn post(_: &ResourcePath<Self>, _: (), _: &Parts, library: &Library) -> u32 {
            library.note("add shelf");
            2
        }
    }

    impl PresentPost for Shelves {
        fn present(_: &ResourcePath<Self>, shelf: u32) -> Outcome {
            Outcome::new(StatusCode::CREATED)
                .location(&Shelf { shelf }.path())
                .view(shown("Shelf added", "Shelf added"))
        }
    }

    #[derive(Default, Serialize, Deserialize)]
    struct SignIn;

    impl Resource for SignIn {
        type Parent = Site;
        const PATH: &'static str = "/sign-in";
    }

    /// A resource that sends every reader to sign in, and one nested in it.
    #[derive(Serialize, Deserialize)]
    struct Members;

    impl Resource for Members {
        type Parent = Site;
        const PATH: &'static str = "/members";
    }

    impl Get for Members {
        type State = Library;
        type ReadModel = ();

        async fn get(_: &ResourcePath<Self>, _: &Parts, library: &Library) {
            library.note("members");
        }
    }

    impl PresentGet for Members {
        fn present(_: &ResourcePath<Self>, _: (), _: bool) -> Outcome {
            Outcome::see_other(&SignIn.path())
        }
    }

    #[derive(Serialize, Deserialize)]
    struct Profile;

    impl Resource for Profile {
        type Parent = Members;
        const PATH: &'static str = "/profile";
    }

    impl Get for Profile {
        type State = Library;
        type ReadModel = ();

        async fn get(_: &ResourcePath<Self>, _: &Parts, library: &Library) {
            library.note("profile");
        }
    }

    impl PresentGet for Profile {
        fn present(_: &ResourcePath<Self>, _: (), _: bool) -> Outcome {
            Outcome::ok(shown("Profile", "Profile"))
        }
    }

    fn library() -> (Router, Library) {
        let library = Library::default();
        let registered = || -> Result<Router<Library>, Misdeclared> {
            Router::new()
                .get::<Site>()?
                .get::<Shelves>()?
                .post::<Shelves>()?
                .get::<Shelf>()?
                .get::<Books>()?
                .get::<Rename>()?
                .post::<Rename>()?
                .get::<Profile>()
        };
        (registered().unwrap().with_state(library.clone()), library)
    }

    async fn post_form(router: Router, path: &str, form: &'static str) -> Response {
        let request = Request::post(path).body(Body::from(form)).unwrap();
        router.oneshot(request).await.unwrap()
    }

    const SITE: &str = "<title>Books</title><main id=\"site-outlet\">";

    #[tokio::test]
    async fn each_resource_down_the_path_is_asked_and_its_view_fills_the_outlet_above() {
        let (router, library) = library();

        let response = get_path(router, "/shelves/1/books").await;

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            body(response).await,
            format!(
                "{SITE}Shelf Poetry<div id=\"site-shelf-outlet\">\
                 Books<div id=\"site-shelf-books-outlet\"></div></div></main>"
            )
        );
        assert_eq!(library.ran(), ["site", "shelf", "books"]);
    }

    #[tokio::test]
    async fn the_root_resource_draws_content_of_its_own_only_when_nothing_is_nested() {
        let alone = body(get_path(library().0, "/").await).await;
        let around = body(get_path(library().0, "/shelves").await).await;

        assert_eq!(
            alone,
            "<title>Welcome</title><h1>Welcome</h1><main id=\"site-outlet\"></main>"
        );
        assert!(!around.contains("<h1>Welcome</h1>"), "{around}");
    }

    #[tokio::test]
    async fn a_resource_with_nothing_nested_can_answer_see_other_to_one_nested_in_it() {
        let (router, library) = library();

        let response = get_path(router, "/shelves/1").await;

        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        assert_eq!(response.headers()[LOCATION], "/shelves/1/books");
        assert_eq!(body(response).await, "");
        assert_eq!(library.ran(), ["site", "shelf"]);
    }

    #[tokio::test]
    async fn the_first_outcome_that_is_not_ok_is_drawn_in_its_place_and_nothing_below_is_asked() {
        let (router, library) = library();

        let response = get_path(router, "/shelves/9/books").await;

        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert_eq!(
            body(response).await,
            "<title>No shelf</title><main id=\"site-outlet\">\
             No such shelf<div id=\"site-shelf-outlet\"></div></main>"
        );
        assert_eq!(library.ran(), ["site", "shelf"]);
    }

    #[tokio::test]
    async fn a_missing_resource_with_nothing_nested_is_not_found_and_not_redirected() {
        let response = get_path(library().0, "/shelves/9").await;

        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert!(!response.headers().contains_key(LOCATION));
    }

    #[tokio::test]
    async fn an_ancestors_outcome_with_no_view_is_the_whole_response() {
        let (router, library) = library();

        let response = get_path(router, "/members/profile").await;

        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        assert_eq!(response.headers()[LOCATION], "/sign-in");
        assert_eq!(body(response).await, "");
        assert_eq!(library.ran(), ["site", "members"]);
    }

    #[tokio::test]
    async fn a_refused_post_draws_its_view_inside_the_views_of_the_resources_around() {
        let (router, library) = library();

        let response = post_form(router, "/shelves/1/rename", "name=Prose").await;

        assert_eq!(response.status(), StatusCode::CONFLICT);
        assert_eq!(
            body(response).await,
            "<title>Rename</title><main id=\"site-outlet\">\
             Shelf Poetry<div id=\"site-shelf-outlet\">\
             <form>Prose is taken</form><div id=\"site-shelf-rename-outlet\"></div></div></main>"
        );
        assert_eq!(library.ran(), ["rename", "site", "shelf"]);
    }

    #[tokio::test]
    async fn an_accepted_post_answers_see_other_and_asks_no_resource_around() {
        let (router, library) = library();

        let response = post_form(router, "/shelves/1/rename", "name=Verse").await;

        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        assert_eq!(response.headers()[LOCATION], "/shelves/1");
        assert_eq!(body(response).await, "");
        assert_eq!(library.ran(), ["rename"]);
    }

    #[tokio::test]
    async fn a_post_answers_created_with_a_location_and_a_view() {
        let (router, library) = library();

        let response = post_form(router, "/shelves", "").await;

        assert_eq!(response.status(), StatusCode::CREATED);
        assert_eq!(response.headers()[LOCATION], "/shelves/2");
        assert_eq!(
            body(response).await,
            "<title>Shelf added</title><main id=\"site-outlet\">\
             Shelf added<div id=\"site-shelves-outlet\"></div></main>"
        );
        assert_eq!(library.ran(), ["add shelf", "site"]);
    }

    #[tokio::test]
    async fn a_body_that_does_not_parse_is_rejected_and_no_controller_runs() {
        let (router, library) = library();

        let response = post_form(router, "/shelves/1/rename", "title=Prose").await;

        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert!(library.ran().is_empty());
    }

    #[tokio::test]
    async fn a_command_runs_before_the_resources_around_it_are_asked() {
        let (router, library) = library();

        let response = post_form(router, "/shelves/9/rename", "name=Prose").await;

        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert_eq!(library.ran(), ["rename", "site", "shelf"]);
    }
}
