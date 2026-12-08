use axum::http::request::Parts;
use htmx_rust::{
    Answer, Get, Html, Outlet, Related, Relation, Resource, ResourceUrl, ResourceUrlAsText,
    UntypedUrl, UrlPattern, View,
};
use maud::{DOCTYPE, Markup, PreEscaped, html};

use crate::{
    clinic::Clinic,
    doctors::{self, DOCTORS, DoctorsUrl},
    specialty::Specialty,
};

pub struct HomeUrl;

impl ResourceUrl for HomeUrl {
    type Parameters = ();

    const URL_PATTERN: UrlPattern = UrlPattern::ROOT;

    fn from_parameters((): ()) -> Self {
        Self
    }

    fn parameters(&self) {}
}

impl Get for HomeUrl {
    type State = Clinic;
    type Resource = Home;
    type View = HomeView;

    async fn get(self, _request: &Parts, clinic: &Clinic) -> Home {
        clinic.home().await
    }

    fn present(home: Home) -> Answer<HomeView> {
        Answer::ok(HomeView(home))
    }
}

pub struct Home {
    pub clinic: &'static str,
    pub specialties: &'static [Specialty],
}

impl Resource for Home {
    type CanonicalUrl = HomeUrl;

    fn canonical_url(&self) -> HomeUrl {
        HomeUrl
    }
}

impl Related for Home {
    fn get_related_url(&self, relation: Relation) -> Option<UntypedUrl> {
        match relation {
            doctors::DOCTORS => Some(DoctorsUrl::of_first_page_of(None).into()),
            _ => None,
        }
    }
}

pub struct HomeView(Home);

fn links_to_each_search_of(home: &Home) -> Markup {
    html! {
        nav aria-label="Doctors" {
            ul {
                @if let Some(all_doctors) = home.get_related_url(DOCTORS) {
                    li { a href=(all_doctors) { "All doctors" } }
                }
                @for specialty in home.specialties {
                    @if let Some(its_doctors) = specialty.get_related_url(DOCTORS) {
                        li { a href=(its_doctors) { (specialty.name()) } }
                    }
                }
            }
        }
    }
}

impl View for HomeView {
    fn title(&self) -> String {
        self.0.clinic.to_owned()
    }

    fn draw(&self, outlet: &Outlet) -> Html {
        let home = &self.0;
        html! {
            (DOCTYPE)
            html lang="en" {
                head {
                    meta charset="utf-8";
                    meta name="viewport" content="width=device-width, initial-scale=1";
                    title { (outlet.title_of_innermost_view()) }
                    style { (PreEscaped(include_str!("home.css"))) }
                }
                body {
                    header {
                        a href=(home.canonical_url().display()) { (home.clinic) }
                        (links_to_each_search_of(home))
                    }
                    main {
                        @if let Some(drawn_inside) = outlet.drawn_inside() {
                            (drawn_inside)
                        } @else {
                            h1 { (home.clinic) }
                            p { "The links above search its doctors." }
                        }
                    }
                }
            }
        }
        .into()
    }
}
