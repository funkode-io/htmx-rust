use htmx_rust::{FailurePage, Html, Outlet, PublicFailure, View};
use maud::html;

use crate::layout::document;

pub struct ClinicFailurePage {
    pub clinic_name: &'static str,
}

impl FailurePage for ClinicFailurePage {
    type FailureView = FailureView;

    fn draw_document(&self, outlet: &Outlet) -> Html {
        document(
            outlet.title_of_innermost_view(),
            html! { strong { (self.clinic_name) } },
            html! {
                @if let Some(failure_drawn) = outlet.drawn_inside() {
                    (failure_drawn)
                }
            },
        )
        .into()
    }
}

pub struct FailureView(PublicFailure);

impl From<PublicFailure> for FailureView {
    fn from(public_failure: PublicFailure) -> Self {
        Self(public_failure)
    }
}

impl View for FailureView {
    fn title(&self) -> String {
        self.0.kind().to_string()
    }

    fn draw(&self, _outlet: &Outlet) -> Html {
        html! {
            h1 { (self.0.kind()) }
            p { (self.0) }
        }
        .into()
    }
}
