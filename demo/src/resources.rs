//! The resources, and for each the controller and the presenter of every
//! method it answers. A controller calls one use case of the application; a
//! presenter says what its answer means for the reader.

use axum::http::{StatusCode, request::Parts};
use htmx_rust::{Get, NoParent, Outcome, Post, PresentGet, PresentPost, Resource, ResourcePath};
use serde::{Deserialize, Serialize};

use crate::{
    application::{self, Application, TAGS},
    views::{
        CatalogCreated, CatalogFrame, CatalogSearch, Document, FoundCatalog, ItemsTab, ListedItem,
        NotFound, OpenItem, RemovalConfirmation, Tab, Tabs, TagChoice, TagsTab,
    },
};

fn not_found(what: impl Into<String>) -> Outcome {
    Outcome::new(StatusCode::NOT_FOUND).view(NotFound { what: what.into() })
}

/// `/`
#[derive(Default, Serialize, Deserialize)]
pub struct Site;

impl Resource for Site {
    type Parent = NoParent;
}

impl Get for Site {
    type State = Application;
    type ReadModel = ();

    async fn get(_: &ResourcePath<Self>, _: &Parts, _: &Application) {}
}

impl PresentGet for Site {
    fn present(at: &ResourcePath<Self>, _: (), nested: bool) -> Outcome {
        Outcome::ok(Document {
            home: at.clone(),
            catalogs: Catalogs::default().path(),
            shows_home: !nested,
        })
    }
}

/// `/catalogs?q=tea&tag=hot&tag=iced`
#[derive(Default, Serialize, Deserialize)]
pub struct Catalogs {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    q: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    tag: Vec<String>,
}

impl Resource for Catalogs {
    type Parent = Site;
    const PATH: &'static str = "/catalogs";
}

impl Get for Catalogs {
    type State = Application;
    type ReadModel = Vec<application::Catalog>;

    async fn get(
        at: &ResourcePath<Self>,
        _: &Parts,
        application: &Application,
    ) -> Vec<application::Catalog> {
        application
            .catalogs_named_like_and_tagged_with_all(&at.q, &at.tag)
            .await
    }
}

impl PresentGet for Catalogs {
    fn present(at: &ResourcePath<Self>, found: Vec<application::Catalog>, _: bool) -> Outcome {
        let found_catalog = |catalog: application::Catalog| {
            let open = Catalog {
                catalog_id: catalog.id,
            }
            .path();
            FoundCatalog {
                name: catalog.name,
                remove: open.to(Remove),
                open,
            }
        };
        let tag_choice = |tag| TagChoice {
            tag,
            is_searched: at.tag.iter().any(|searched| searched == tag),
        };
        Outcome::ok(CatalogSearch {
            search: Catalogs::default().path(),
            searched_name: at.q.clone(),
            tags: TAGS.into_iter().map(tag_choice).collect(),
            found: found.into_iter().map(found_catalog).collect(),
            home: at.parent().clone(),
        })
    }
}

impl Post for Catalogs {
    type State = Application;
    type Body = ();
    type CommandResult = application::Catalog;

    async fn post(
        _: &ResourcePath<Self>,
        _: (),
        _: &Parts,
        application: &Application,
    ) -> application::Catalog {
        application.start_catalog().await
    }
}

impl PresentPost for Catalogs {
    fn present(_: &ResourcePath<Self>, started: application::Catalog) -> Outcome {
        let created = Catalog {
            catalog_id: started.id,
        }
        .path();
        Outcome::new(StatusCode::CREATED)
            .location(&created)
            .view(CatalogCreated {
                name: started.name,
                created,
                catalogs: Catalogs::default().path(),
            })
    }
}

/// `/catalogs/1`, nested in the site beside the catalogs, not inside them.
#[derive(Serialize, Deserialize)]
pub struct Catalog {
    catalog_id: u32,
}

impl Resource for Catalog {
    type Parent = Site;
    const PATH: &'static str = "/catalogs/{catalog_id}";
}

impl Get for Catalog {
    type State = Application;
    type ReadModel = Option<application::Catalog>;

    async fn get(
        at: &ResourcePath<Self>,
        _: &Parts,
        application: &Application,
    ) -> Option<application::Catalog> {
        application.catalog(at.catalog_id).await
    }
}

impl PresentGet for Catalog {
    fn present(
        at: &ResourcePath<Self>,
        catalog: Option<application::Catalog>,
        nested: bool,
    ) -> Outcome {
        match catalog {
            None => not_found(format!("catalog {}", at.catalog_id)),
            Some(catalog) if nested => Outcome::ok(CatalogFrame {
                name: catalog.name,
                catalogs: Catalogs::default().path(),
            }),
            Some(_) => Outcome::see_other(&at.to(Items)),
        }
    }
}

fn tabs(catalog: &ResourcePath<Catalog>, open: Tab) -> Tabs {
    Tabs {
        items: catalog.to(Items),
        tags: catalog.to(Tags),
        open,
    }
}

/// `/catalogs/1/tags`
#[derive(Serialize, Deserialize)]
pub struct Tags;

impl Resource for Tags {
    type Parent = Catalog;
    const PATH: &'static str = "/tags";
}

impl Get for Tags {
    type State = Application;
    type ReadModel = Option<application::Catalog>;

    async fn get(
        at: &ResourcePath<Self>,
        _: &Parts,
        application: &Application,
    ) -> Option<application::Catalog> {
        application.catalog(at.parent().catalog_id).await
    }
}

impl PresentGet for Tags {
    fn present(at: &ResourcePath<Self>, catalog: Option<application::Catalog>, _: bool) -> Outcome {
        match catalog {
            None => not_found("such catalog"),
            Some(catalog) => Outcome::ok(TagsTab {
                tabs: tabs(at.parent(), Tab::Tags),
                tags: catalog.tags,
            }),
        }
    }
}

/// `/catalogs/1/items`
#[derive(Serialize, Deserialize)]
pub struct Items;

impl Resource for Items {
    type Parent = Catalog;
    const PATH: &'static str = "/items";
}

impl Get for Items {
    type State = Application;
    type ReadModel = Option<application::Catalog>;

    async fn get(
        at: &ResourcePath<Self>,
        _: &Parts,
        application: &Application,
    ) -> Option<application::Catalog> {
        application.catalog(at.parent().catalog_id).await
    }
}

impl PresentGet for Items {
    fn present(at: &ResourcePath<Self>, catalog: Option<application::Catalog>, _: bool) -> Outcome {
        let listed_item = |name: &'static str| ListedItem {
            name,
            open: at.to(Item { item: name.into() }),
        };
        match catalog {
            None => not_found("such catalog"),
            Some(catalog) => Outcome::ok(ItemsTab {
                tabs: tabs(at.parent(), Tab::Items),
                items: catalog.items.into_iter().map(listed_item).collect(),
            }),
        }
    }
}

/// `/catalogs/1/items/Sencha`
#[derive(Serialize, Deserialize)]
pub struct Item {
    item: String,
}

impl Resource for Item {
    type Parent = Items;
    const PATH: &'static str = "/{item}";
}

impl Get for Item {
    type State = Application;
    type ReadModel = Option<application::Item>;

    async fn get(
        at: &ResourcePath<Self>,
        _: &Parts,
        application: &Application,
    ) -> Option<application::Item> {
        let catalog = at.parent().parent();
        application.item(catalog.catalog_id, &at.item).await
    }
}

impl PresentGet for Item {
    fn present(at: &ResourcePath<Self>, item: Option<application::Item>, _: bool) -> Outcome {
        match item {
            None => not_found(format!("item {} here", at.item)),
            Some(item) => Outcome::ok(OpenItem {
                name: item.name,
                catalog_name: item.catalog_name,
                close: at.parent().clone(),
            }),
        }
    }
}

/// `/catalogs/1/remove`: a GET asks, and the form it shows posts to this same
/// address.
#[derive(Serialize, Deserialize)]
pub struct Remove;

impl Resource for Remove {
    type Parent = Catalog;
    const PATH: &'static str = "/remove";
}

impl Get for Remove {
    type State = Application;
    type ReadModel = Option<application::Catalog>;

    async fn get(
        at: &ResourcePath<Self>,
        _: &Parts,
        application: &Application,
    ) -> Option<application::Catalog> {
        application.catalog(at.parent().catalog_id).await
    }
}

impl PresentGet for Remove {
    fn present(at: &ResourcePath<Self>, catalog: Option<application::Catalog>, _: bool) -> Outcome {
        match catalog {
            None => not_found("such catalog"),
            Some(catalog) => Outcome::ok(RemovalConfirmation {
                catalog_name: catalog.name,
                remove: at.clone(),
                keep: at.parent().clone(),
            }),
        }
    }
}

impl Post for Remove {
    type State = Application;
    type Body = ();
    type CommandResult = ();

    async fn post(at: &ResourcePath<Self>, _: (), _: &Parts, application: &Application) {
        application.remove_catalog(at.parent().catalog_id).await;
    }
}

impl PresentPost for Remove {
    fn present(_: &ResourcePath<Self>, _: ()) -> Outcome {
        Outcome::see_other(&Catalogs::default().path())
    }
}
