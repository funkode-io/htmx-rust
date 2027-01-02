use axum::{
    http::StatusCode,
    response::{self, IntoResponse, Response},
};

use crate::{Failure, Html, Outlet, PublicFailure, View};

/// The one page an app has for every failure that is an error, which it gives to its routes
/// ([`UrlRoutes::new`](crate::UrlRoutes::new)): the whole document around the view of a
/// failure. It names that view and does not make it.
///
/// It is pure, as a view is: it does not wait, cannot fail, and sees neither the request nor
/// the application's state. It calls no use case, so it is drawn when none of them answers.
/// It draws no URL yet: it gets one only from what a use case returned, or it is the URL the
/// client requested, and today a failure gives none and the library gives it none.
///
/// The view of a failure is made from a [`PublicFailure`] by the standard conversion
/// (`From`), and the library draws it as any view ([`View::draw`]). A `PublicFailure` is the
/// part of the failure that may be disclosed to a user: what the error displays (`Display`),
/// which holds nothing of an internal error, its kind, and whether and when to retry.
/// Nothing of the cause is in it:
///
#[cfg_attr(feature = "maud", doc = "```")]
#[cfg_attr(not(feature = "maud"), doc = "```ignore")]
/// use htmx_rust::{
///     Failure, FailurePage, Html, Outlet, PublicFailure, View, actionable_error::Error,
/// };
/// use maud::{DOCTYPE, html};
///
/// pub struct ClinicFailurePage;
///
/// impl FailurePage for ClinicFailurePage {
///     type FailureView = FailureView;
///
///     fn draw_document(&self, outlet: &Outlet) -> Html {
///         html! {
///             (DOCTYPE)
///             html {
///                 head { title { (outlet.title_of_innermost_view()) } }
///                 body {
///                     header { "Seaside Clinic" }
///                     main {
///                         @if let Some(failure_drawn) = outlet.drawn_inside() { (failure_drawn) }
///                     }
///                 }
///             }
///         }
///         .into()
///     }
/// }
///
/// pub struct FailureView(PublicFailure);
///
/// impl From<PublicFailure> for FailureView {
///     fn from(public_failure: PublicFailure) -> Self {
///         Self(public_failure)
///     }
/// }
///
/// impl View for FailureView {
///     fn title(&self) -> String {
///         self.0.kind().to_string()
///     }
///
///     fn draw(&self, _outlet: &Outlet) -> Html {
///         html! { p { (self.0) } }.into()
///     }
/// }
///
/// let no_table = Failure::from(Error::internal("the table doctors does not exist"));
/// let view_of_an_internal_error = FailureView::from(PublicFailure::from(no_table));
///
/// assert_eq!(view_of_an_internal_error.title(), "Internal Error");
/// assert_eq!(
///     view_of_an_internal_error.draw(&Outlet::with_nothing_inside("Internal Error")).as_str(),
///     "<p>Internal server error</p>"
/// );
///
/// let outlet_with_a_failure = Outlet::with(Html::trusted("<p>doctor 99 was not found</p>"), "Not Found");
///
/// assert_eq!(
///     ClinicFailurePage.draw_document(&outlet_with_a_failure).as_str(),
///     "<!DOCTYPE html><html><head><title>Not Found</title></head><body>\
///      <header>Seaside Clinic</header><main><p>doctor 99 was not found</p></main>\
///      </body></html>"
/// );
/// ```
///
/// A view that is not made from a `PublicFailure` is the view of no failure page:
///
/// ```compile_fail,E0277
/// use htmx_rust::{FailurePage, Html, Outlet, View};
///
/// pub struct ClinicFailurePage;
///
/// impl FailurePage for ClinicFailurePage {
///     type FailureView = FailureView;
///
///     fn draw_document(&self, outlet: &Outlet) -> Html {
///         outlet.drawn_inside().cloned().unwrap_or_default()
///     }
/// }
///
/// pub struct FailureView;
///
/// impl View for FailureView {
///     fn title(&self) -> String {
///         "Something went wrong".to_owned()
///     }
///
///     fn draw(&self, _outlet: &Outlet) -> Html {
///         Html::trusted("<p>Something went wrong</p>")
///     }
/// }
/// ```
pub trait FailurePage: Send + Sync + 'static {
    /// What draws a failure: what went wrong, and its title, which is the title of the
    /// document. No view is drawn inside it, so it does not read its outlet.
    type FailureView: View + From<PublicFailure>;

    /// The whole document, with what `outlet` holds at the one place where the view of the
    /// failure is drawn. What it draws holds that HTML as it received it, or the request is
    /// answered `500` with nothing drawn.
    fn draw_document(&self, outlet: &Outlet) -> Html;
}

/// The answer to a request whose use case gave `failure`: the status of the kind of its error,
/// with what its view draws in the outlet of the document of `failure_page`.
///
/// `500` with nothing drawn when that document does not hold what the view drew.
pub(crate) fn answer_drawn_in<F: FailurePage>(failure_page: &F, failure: Failure) -> Response {
    let status_code = failure.status_code();
    let failure_view = F::FailureView::from(PublicFailure::from(failure));
    let outlet_of_the_failure_view = Outlet::with_nothing_inside(failure_view.title());
    let failure_drawn = failure_view.draw(&outlet_of_the_failure_view);
    let outlet_of_the_document = Outlet::with(
        failure_drawn,
        outlet_of_the_failure_view.into_title_of_innermost_view(),
    );
    let document = failure_page.draw_document(&outlet_of_the_document);
    if !outlet_of_the_document.what_is_drawn_inside_is_held_by(&document) {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    (status_code, response::Html(String::from(document))).into_response()
}
