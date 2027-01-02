use htmx_rust::{FailurePage, Html, Outlet, PublicFailure, View};

pub struct ClinicFailurePage;

pub fn in_the_failure_page(title: &str, failure_drawn: &str) -> String {
    format!(
        "<html><head><title>{title}</title></head><body><header>Seaside</header>\
         <main>{failure_drawn}</main></body></html>"
    )
}

impl FailurePage for ClinicFailurePage {
    type FailureView = FailureView;

    fn draw_document(&self, outlet: &Outlet) -> Html {
        Html::trusted(in_the_failure_page(
            outlet.title_of_innermost_view(),
            outlet.drawn_inside().map_or("", Html::as_str),
        ))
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

    #[cfg(feature = "maud")]
    fn draw(&self, _outlet: &Outlet) -> Html {
        maud::html! { p { (self.0) } }.into()
    }

    #[cfg(not(feature = "maud"))]
    fn draw(&self, _outlet: &Outlet) -> Html {
        Html::trusted(format!("<p>{}</p>", self.0))
    }
}
