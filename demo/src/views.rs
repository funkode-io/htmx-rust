//! The views: each holds what it draws, links included, and draws it. None
//! knows of the application, of a request or of the views around it.

use htmx_rust::{Html, Outlet, ResourcePath, View};
use maud::{DOCTYPE, Markup, html};

use crate::resources::{Catalog, Catalogs, Item, Items, Remove, Site, Tags};

pub struct Document {
    pub home: ResourcePath<Site>,
    pub catalogs: ResourcePath<Catalogs>,
    pub shows_home: bool,
}

impl View for Document {
    fn title(&self) -> String {
        "Home".into()
    }

    fn render(&self, outlet: Outlet) -> impl Into<Html> {
        let outlet_selector = format!("#{}", outlet.id);
        html! {
            (DOCTYPE)
            html lang="en" {
                head {
                    meta charset="utf-8";
                    title { (outlet.title) }
                    style { "[aria-current] { font-weight: bold; text-decoration: none }" }
                    script src="/htmx.js" defer {}
                }
                // Every link and form below inherits these: htmx sends them
                // and swaps this outlet. Until the server sends only the outlet
                // a request names (ADR 1), every answer is the whole document,
                // so `hx-select` takes the outlet out of it in the browser.
                body
                    hx-boost:inherited="true"
                    hx-target:inherited=(outlet_selector)
                    hx-select:inherited=(outlet_selector)
                    hx-swap:inherited="outerHTML"
                {
                    nav {
                        a href=(self.home) { "Home" }
                        " "
                        a href=(self.catalogs) { "Catalogs" }
                    }
                    main id=(outlet.id) {
                        @if self.shows_home {
                            h1 { "Home" }
                            p { "Every address here shows the same thing on a click and on a refresh." }
                            p { a href=(self.catalogs) { "See the catalogs" } }
                            form method="post" action=(self.catalogs) {
                                button { "Start a catalog" }
                            }
                        } @else {
                            (outlet.content)
                        }
                    }
                }
            }
        }
    }
}

pub struct NotFound {
    pub what: String,
}

impl View for NotFound {
    fn title(&self) -> String {
        "Not found".into()
    }

    fn render(&self, _: Outlet) -> impl Into<Html> {
        html! { p { "There is no " (self.what) "." } }
    }
}

pub struct TagChoice {
    pub tag: &'static str,
    pub is_searched: bool,
}

pub struct FoundCatalog {
    pub name: String,
    pub open: ResourcePath<Catalog>,
    pub remove: ResourcePath<Remove>,
}

pub struct CatalogSearch {
    pub search: ResourcePath<Catalogs>,
    pub searched_name: String,
    pub tags: Vec<TagChoice>,
    pub found: Vec<FoundCatalog>,
    pub home: ResourcePath<Site>,
}

impl View for CatalogSearch {
    fn title(&self) -> String {
        "Catalogs".into()
    }

    fn render(&self, _: Outlet) -> impl Into<Html> {
        html! {
            h1 { "Catalogs" }
            form action=(self.search) {
                label { "Name " input type="search" name="q" value=(self.searched_name); }
                " "
                @for TagChoice { tag, is_searched } in &self.tags {
                    label {
                        input type="checkbox" name="tag" value=(tag) checked[*is_searched];
                        " " (tag)
                    }
                    " "
                }
                button { "Search" }
            }
            ul {
                @for FoundCatalog { name, open, remove } in &self.found {
                    li {
                        a href=(open) { (name) }
                        " "
                        a href=(remove) { "Remove " (name) }
                    }
                }
            }
            p { a href=(self.home) { "Back home" } }
        }
    }
}

pub struct CatalogCreated {
    pub name: String,
    pub created: ResourcePath<Catalog>,
    pub catalogs: ResourcePath<Catalogs>,
}

impl View for CatalogCreated {
    fn title(&self) -> String {
        "Catalog created".into()
    }

    fn render(&self, _: Outlet) -> impl Into<Html> {
        html! {
            h1 { "Catalog created" }
            p { strong { (self.name) } " is among the catalogs now." }
            p { a href=(self.created) { "View " (self.name) } }
            p { a href=(self.catalogs) { "See the catalogs" } }
        }
    }
}

pub struct CatalogFrame {
    pub name: String,
    pub catalogs: ResourcePath<Catalogs>,
}

impl View for CatalogFrame {
    fn render(&self, outlet: Outlet) -> impl Into<Html> {
        html! {
            h1 { (self.name) }
            section id=(outlet.id) { (outlet.content) }
            p { a href=(self.catalogs) { "All catalogs" } }
        }
    }
}

#[derive(PartialEq)]
pub enum Tab {
    Items,
    Tags,
}

pub struct Tabs {
    pub items: ResourcePath<Items>,
    pub tags: ResourcePath<Tags>,
    pub open: Tab,
}

impl Tabs {
    fn draw(&self) -> Markup {
        let marks_the_open_tab = |tab: Tab| (tab == self.open).then_some("page");
        html! {
            nav {
                a href=(self.items) aria-current=[marks_the_open_tab(Tab::Items)] { "Items" }
                " "
                a href=(self.tags) aria-current=[marks_the_open_tab(Tab::Tags)] { "Tags" }
            }
        }
    }
}

pub struct TagsTab {
    pub tabs: Tabs,
    pub tags: Vec<&'static str>,
}

impl View for TagsTab {
    fn title(&self) -> String {
        "Tags".into()
    }

    fn render(&self, _: Outlet) -> impl Into<Html> {
        html! {
            (self.tabs.draw())
            h2 { "Tags" }
            ul {
                @for tag in &self.tags {
                    li { (tag) }
                }
            }
        }
    }
}

pub struct ListedItem {
    pub name: &'static str,
    pub open: ResourcePath<Item>,
}

pub struct ItemsTab {
    pub tabs: Tabs,
    pub items: Vec<ListedItem>,
}

impl View for ItemsTab {
    fn title(&self) -> String {
        "Items".into()
    }

    fn render(&self, outlet: Outlet) -> impl Into<Html> {
        html! {
            (self.tabs.draw())
            h2 { "Items" }
            ul {
                @for ListedItem { name, open } in &self.items {
                    li { a href=(open) { (name) } }
                }
            }
            div id=(outlet.id) { (outlet.content) }
        }
    }
}

pub struct OpenItem {
    pub name: &'static str,
    pub catalog_name: String,
    pub close: ResourcePath<Items>,
}

impl View for OpenItem {
    fn title(&self) -> String {
        "Item".into()
    }

    fn render(&self, _: Outlet) -> impl Into<Html> {
        html! {
            h3 { (self.name) }
            p { "One of the items of " (self.catalog_name) "." }
            p { a href=(self.close) { "Close" } }
        }
    }
}

pub struct RemovalConfirmation {
    pub catalog_name: String,
    pub remove: ResourcePath<Remove>,
    pub keep: ResourcePath<Catalog>,
}

impl View for RemovalConfirmation {
    fn title(&self) -> String {
        "Remove catalog".into()
    }

    fn render(&self, _: Outlet) -> impl Into<Html> {
        html! {
            h2 { "Remove " (self.catalog_name) "?" }
            form method="post" action=(self.remove) {
                button { "Remove " (self.catalog_name) }
            }
            p { a href=(self.keep) { "Keep it" } }
        }
    }
}
