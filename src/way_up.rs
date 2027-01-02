use std::ops::ControlFlow;

use axum::{
    Router,
    body::Body,
    extract::Request,
    http::{
        Extensions, HeaderMap, HeaderName, StatusCode, Uri,
        header::{
            CONTENT_ENCODING, CONTENT_LANGUAGE, CONTENT_LENGTH, CONTENT_TYPE, ETAG, LAST_MODIFIED,
            VARY,
        },
        request::Parts,
    },
    middleware::{self, Next},
    response::{self, IntoResponse, Response},
};

use crate::{Html, Outlet, PrintedUrl, View};

/// The most views the library draws one inside another for one request. A way up with more,
/// such as one that leads back to where it started, is answered `500`.
pub const MOST_VIEWS_ONE_INSIDE_ANOTHER: usize = 16;

/// The last call an app makes on its router: each view it answers is then drawn inside the
/// views on its way up. The view at the `up` of what the use case returned, then the view at
/// the `up` of that one, until one gives no `up`.
///
/// Each `up` is asked of the app as a GET of its own, with the headers of the request that was
/// sent, so the routes and the layers of the app answer it as they answer a client. What they
/// answer that is no view of the library, such as the redirect of a layer that asks to sign in
/// or the `404` of a URL with no route, is what the client receives, and so is an answer a
/// layer made other than `200`. axum's `OriginalUri` stays the URL the client requested.
///
/// A use case that fails on the way up ends it: the client receives the answer of that
/// failure, whole, its status, its headers and its body, which is the failure in the app's
/// [`FailurePage`](crate::FailurePage). What had been answered before it is not sent, and
/// neither are its headers, and no `up` above is asked for.
///
/// A document with no failure is sent with the headers of the answer to the URL requested,
/// but for those that describe the body (`Content-Type`, `Content-Encoding`,
/// `Content-Language`, `Content-Length`, `ETag`, `Last-Modified`), which come with the
/// document, and with the `Vary` of both.
///
/// ```
/// use axum::Router;
/// use htmx_rust::{DrawViewsInsideOneAnother, UrlRoutes};
/// # use htmx_rust::{FailurePage, Html, Outlet, PublicFailure, View};
/// #
/// # pub struct ClinicFailurePage;
/// #
/// # impl FailurePage for ClinicFailurePage {
/// #     type FailureView = FailureView;
/// #
/// #     fn draw_document(&self, outlet: &Outlet) -> Html {
/// #         outlet.drawn_inside().cloned().unwrap_or_default()
/// #     }
/// # }
/// #
/// # pub struct FailureView(PublicFailure);
/// #
/// # impl From<PublicFailure> for FailureView {
/// #     fn from(public_failure: PublicFailure) -> Self {
/// #         Self(public_failure)
/// #     }
/// # }
/// #
/// # impl View for FailureView {
/// #     fn title(&self) -> String {
/// #         self.0.kind().to_string()
/// #     }
/// #
/// #     fn draw(&self, _outlet: &Outlet) -> Html {
/// #         Html::trusted(format!("<h1>{}</h1>", self.0.kind()))
/// #     }
/// # }
///
/// # fn main() -> Result<(), htmx_rust::UrlRoutesAtOnePlace> {
/// let app: Router = UrlRoutes::new(ClinicFailurePage)
///     .router()?
///     .with_state(())
///     .drawing_views_inside_one_another();
/// # Ok(())
/// # }
/// ```
///
/// A layer added after this call runs once for a request, and not for an `up`.
pub trait DrawViewsInsideOneAnother {
    /// This app, with each view it answers drawn inside the views on its way up.
    fn drawing_views_inside_one_another(self) -> Router;
}

impl DrawViewsInsideOneAnother for Router {
    fn drawing_views_inside_one_another(self) -> Router {
        Router::new()
            .fallback_service(self)
            .layer(middleware::from_fn(answer_inside_the_views_on_the_way_up))
    }
}

/// In the extensions of a request: the views on the way up of what answers it are drawn.
#[derive(Clone)]
struct ViewsOnTheWayUpAreDrawn;

/// In the extensions of an answer: a view that gives no `up` drew it, so it is the document.
#[derive(Clone)]
struct DrawnByAViewWithNoUp;

const HEADERS_THAT_DESCRIBE_THE_BODY: [HeaderName; 6] = [
    CONTENT_TYPE,
    CONTENT_ENCODING,
    CONTENT_LANGUAGE,
    CONTENT_LENGTH,
    ETAG,
    LAST_MODIFIED,
];

/// In the extensions of an answer: what a view drew, to be drawn in the outlet of the view at
/// its `up`.
#[derive(Clone)]
struct DrawnInsideTheViewAtItsUp {
    html: Html,
    title_of_innermost_view: String,
    up_url: PrintedUrl,
}

async fn answer_inside_the_views_on_the_way_up(mut request: Request, app: Next) -> Response {
    request.extensions_mut().insert(ViewsOnTheWayUpAreDrawn);
    let headers = request.headers().clone();
    let extensions = request.extensions().clone();
    let mut answer = app.clone().run(request).await;
    let headers_answered = answer.headers().clone();
    for _view_around in 1..MOST_VIEWS_ONE_INSIDE_ANOTHER {
        match request_of_the_up_or_answer_to_the_client(answer, &headers, &extensions) {
            ControlFlow::Continue(request_of_the_up) => {
                answer = app.clone().run(request_of_the_up).await;
            }
            ControlFlow::Break(answer_to_the_client) => {
                return with_the_headers_answered_to_the_url_requested(
                    answer_to_the_client,
                    headers_answered,
                );
            }
        }
    }
    match request_of_the_up_or_answer_to_the_client(answer, &headers, &extensions) {
        ControlFlow::Continue(_request_of_one_view_too_many) => {
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
        ControlFlow::Break(answer_to_the_client) => {
            with_the_headers_answered_to_the_url_requested(answer_to_the_client, headers_answered)
        }
    }
}

/// `answer` with `headers_answered_to_the_url_requested` when it is the document, keeping its
/// own headers that describe the body and adding its `Vary`. As it is when no view of a
/// resource drew it, as when it is a failure, or a layer made it other than `200`.
fn with_the_headers_answered_to_the_url_requested(
    mut answer: Response,
    mut headers_answered_to_the_url_requested: HeaderMap,
) -> Response {
    let is_the_document = answer
        .extensions_mut()
        .remove::<DrawnByAViewWithNoUp>()
        .is_some();
    if !is_the_document || answer.status() != StatusCode::OK {
        return answer;
    }
    for varies_by in answer.headers().get_all(VARY) {
        let is_already_said = headers_answered_to_the_url_requested
            .get_all(VARY)
            .iter()
            .any(|said| said == varies_by);
        if !is_already_said {
            headers_answered_to_the_url_requested.append(VARY, varies_by.clone());
        }
    }
    for describes_the_body in HEADERS_THAT_DESCRIBE_THE_BODY {
        headers_answered_to_the_url_requested.remove(&describes_the_body);
        for of_the_document in answer.headers().get_all(&describes_the_body) {
            headers_answered_to_the_url_requested
                .append(describes_the_body.clone(), of_the_document.clone());
        }
    }
    *answer.headers_mut() = headers_answered_to_the_url_requested;
    answer
}

/// The GET that asks for the view at the `up` of what `answer` drew, with what it drew for the
/// outlet of that view. Otherwise the answer to the client: `answer` as it is when it holds
/// nothing to draw inside an `up` or a layer made it other than `200`, and `500` when the `up`
/// prints more than `http` holds in a URI.
fn request_of_the_up_or_answer_to_the_client(
    mut answer: Response,
    headers_sent: &HeaderMap,
    extensions_sent: &Extensions,
) -> ControlFlow<Response, Request> {
    if answer.status() != StatusCode::OK {
        return ControlFlow::Break(answer);
    }
    let Some(drawn) = answer
        .extensions_mut()
        .remove::<DrawnInsideTheViewAtItsUp>()
    else {
        return ControlFlow::Break(answer);
    };
    let Ok(uri_of_the_up) = Uri::try_from(drawn.up_url.as_str()) else {
        return ControlFlow::Break(StatusCode::INTERNAL_SERVER_ERROR.into_response());
    };
    let mut request_of_the_up = Request::new(Body::empty());
    *request_of_the_up.uri_mut() = uri_of_the_up;
    *request_of_the_up.headers_mut() = headers_sent.clone();
    *request_of_the_up.extensions_mut() = extensions_sent.clone();
    request_of_the_up
        .extensions_mut()
        .insert(Outlet::with(drawn.html, drawn.title_of_innermost_view));
    ControlFlow::Continue(request_of_the_up)
}

/// What a route answers to a GET with what `view` draws: in the outlet the request holds when
/// it asks for an `up`, and with nothing inside when it is the request a client sent. When
/// `up_url` is given, what it draws is left in the answer for
/// [`DrawViewsInsideOneAnother`] to draw inside the view at that URL.
///
/// `500` when what `view` draws does not hold what is drawn inside it, and when `up_url` is
/// given and nothing draws the views on the way up.
pub(crate) fn answer_drawn_by(
    view: &impl View,
    up_url: Option<PrintedUrl>,
    request: &mut Parts,
) -> Response {
    let outlet = request
        .extensions
        .remove::<Outlet>()
        .unwrap_or_else(|| Outlet::with_nothing_inside(view.title()));
    let html = view.draw(&outlet);
    if !outlet.what_is_drawn_inside_is_held_by(&html) {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    let Some(up_url) = up_url else {
        let mut document = response::Html(String::from(html)).into_response();
        document.extensions_mut().insert(DrawnByAViewWithNoUp);
        return document;
    };
    if request
        .extensions
        .get::<ViewsOnTheWayUpAreDrawn>()
        .is_none()
    {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    let mut answer = StatusCode::OK.into_response();
    answer.extensions_mut().insert(DrawnInsideTheViewAtItsUp {
        html,
        title_of_innermost_view: outlet.into_title_of_innermost_view(),
        up_url,
    });
    answer
}
