use std::future::Future;

use axum::{
    Router,
    body::Bytes,
    extract::{RawPathParams, RawQuery, State},
    http::{
        StatusCode,
        header::{CONTENT_TYPE, LOCATION},
        request::Parts,
    },
    response::{IntoResponse, Response},
    routing,
};

use crate::{
    Html, Outlet, Resource, ResourcePath, View,
    resource::{Chain, outlet},
    url::{self, Misdeclared},
    view::Draw,
};

/// The controller of GET on a resource: it receives the request and calls one
/// use case of the application, a read model, which changes nothing.
///
/// It is the only piece of a GET that waits and that can meet a failure, and
/// it hands on whatever the use case answered, an error included: what that
/// means for the reader is the presenter's to say ([`PresentGet`]).
pub trait Get: Resource {
    /// The application state the controller reads: the router's own.
    type State: Sync;

    /// What the read model answers with, an error included.
    type ReadModel: Send;

    /// Calls the use case for the resource `at` its path. `request` is the
    /// request without its body: its headers, and what the app's own layers
    /// left in its extensions, such as who is signed in.
    fn get(
        at: &ResourcePath<Self>,
        request: &Parts,
        state: &Self::State,
    ) -> impl Future<Output = Self::ReadModel> + Send;
}

/// The presenter of GET on a resource: it turns what the read model answered
/// into an [`Outcome`]. It does not wait and cannot fail.
pub trait PresentGet: Get {
    /// `nested` says whether the request names a resource nested in this one,
    /// whose view will fill this one's outlet. A resource with nothing nested
    /// may draw content of its own, or answer `303` to a resource nested in
    /// it.
    fn present(at: &ResourcePath<Self>, read_model: Self::ReadModel, nested: bool) -> Outcome;
}

/// The controller of POST on a resource: it receives the request and the
/// form's fields and calls one use case of the application, a command.
pub trait Post: Resource {
    /// The application state the controller reads: the router's own.
    type State: Sync;

    /// The form's fields. A body that does not parse into them is answered
    /// `400 Bad Request`, and no controller runs.
    type Body: serde::de::DeserializeOwned + Send;

    /// What the command answers with, an error included.
    type CommandResult: Send;

    /// Calls the use case for the resource `at` its path.
    fn post(
        at: &ResourcePath<Self>,
        body: Self::Body,
        request: &Parts,
        state: &Self::State,
    ) -> impl Future<Output = Self::CommandResult> + Send;
}

/// The presenter of POST on a resource: it turns what the command answered
/// into an [`Outcome`]. It does not wait and cannot fail.
pub trait PresentPost: Post {
    fn present(at: &ResourcePath<Self>, command_result: Self::CommandResult) -> Outcome;
}

/// What a presenter answers with: a status, a `Location` when the status needs
/// one, and a view when there is something to show.
///
/// ```
/// # use htmx_rust::{Html, Outcome, Outlet, View};
/// # use axum::http::StatusCode;
#[doc = include_str!("doctest_resources.txt")]
/// # struct NotFound;
/// # impl View for NotFound {
/// #     fn render(&self, _: Outlet) -> impl Into<Html> { Html::default() }
/// # }
/// let catalog = Catalog { catalog_id: 7, page: None }.path();
///
/// Outcome::ok(NotFound);
/// Outcome::see_other(&catalog);
/// Outcome::new(StatusCode::NOT_FOUND).view(NotFound);
/// Outcome::new(StatusCode::CREATED).location(&catalog).view(NotFound);
/// Outcome::new(StatusCode::NO_CONTENT);
/// ```
pub struct Outcome {
    status: StatusCode,
    location: Option<String>,
    view: Option<Box<dyn Draw>>,
}

impl Outcome {
    /// An outcome with this status, no `Location` and nothing to show.
    pub fn new(status: StatusCode) -> Self {
        Self {
            status,
            location: None,
            view: None,
        }
    }

    /// `200 OK` with a view.
    pub fn ok(view: impl View) -> Self {
        Self::new(StatusCode::OK).view(view)
    }

    /// `303 See Other` to a resource, with nothing to show.
    pub fn see_other<R: Resource>(to: &ResourcePath<R>) -> Self {
        Self::new(StatusCode::SEE_OTHER).location(to)
    }

    /// Shows this view.
    pub fn view(mut self, view: impl View) -> Self {
        self.view = Some(Box::new(view));
        self
    }

    /// Names a resource in the `Location` header.
    pub fn location<R: Resource>(mut self, to: &ResourcePath<R>) -> Self {
        self.location = Some(to.to_string());
        self
    }
}

/// The response to a request, as it is put together going down a resource
/// path: the views drawn so far, each with the id of its outlet, and the
/// status and `Location` of the last outcome.
pub struct Page {
    views: Vec<(String, Box<dyn Draw>)>,
    status: StatusCode,
    location: Option<String>,
}

impl Page {
    fn new() -> Self {
        Self {
            views: Vec::new(),
            status: StatusCode::OK,
            location: None,
        }
    }

    /// Whether every outcome so far was `200` with a view, so that the next
    /// resource down is asked.
    fn is_open(&self) -> bool {
        self.status == StatusCode::OK
    }

    /// Takes the outcome of the resource `R`. Its view goes in the outlet of
    /// the views above; an outcome with nothing to show is the whole response.
    fn answer<R: Resource>(&mut self, outcome: Outcome) {
        self.status = outcome.status;
        self.location = outcome.location;
        match outcome.view {
            Some(view) => self.views.push((outlet::<R>(), view)),
            None => {
                self.views.clear();
                if self.status == StatusCode::OK {
                    self.status = StatusCode::NO_CONTENT;
                }
            }
        }
    }
}

impl IntoResponse for Page {
    fn into_response(self) -> Response {
        let location = self.location.map(|location| [(LOCATION, location)]);
        let Some((_, innermost)) = self.views.last() else {
            return (self.status, location, ()).into_response();
        };
        let title = innermost.title();
        let mut content = Html::default();
        for (id, view) in self.views.iter().rev() {
            content = view.draw(Outlet {
                id: id.clone(),
                content,
                title: title.clone(),
            });
        }
        (
            self.status,
            location,
            [(CONTENT_TYPE, "text/html; charset=utf-8")],
            String::from(content),
        )
            .into_response()
    }
}

/// A resource whose ancestors each answer GET, so that the page around a view
/// of a resource nested in it can be drawn. A resource without a GET
/// controller and presenter is not one, and nothing can be registered below
/// it.
pub trait Around<S>: ask::Ask<S> {}

impl<S, T: ask::Ask<S>> Around<S> for T {}

/// Private, so that only this crate asks.
mod ask {
    use super::*;
    use crate::NoParent;

    pub trait Ask<S>: Chain {
        /// Asks the resources from the root down to this one, each through its
        /// GET controller and presenter, until one answers something other
        /// than `200` with a view.
        fn ask(
            at: &Self::ResourcePath,
            request: &Parts,
            state: &S,
            page: &mut Page,
        ) -> impl Future<Output = ()> + Send;
    }

    impl<S: Sync> Ask<S> for NoParent {
        async fn ask(_: &NoParent, _: &Parts, _: &S, _: &mut Page) {}
    }

    impl<R> Ask<R::State> for R
    where
        R: PresentGet,
        R::Parent: Ask<R::State>,
    {
        async fn ask(at: &ResourcePath<R>, request: &Parts, state: &R::State, page: &mut Page) {
            R::Parent::ask(at.above(), request, state, page).await;
            if page.is_open() {
                let read_model = R::get(at, request, state).await;
                page.answer::<R>(R::present(at, read_model, true));
            }
        }
    }
}

fn bad_request(error: impl ToString) -> Response {
    (StatusCode::BAD_REQUEST, error.to_string()).into_response()
}

/// Registers resources on an [`axum::Router`], beside its ordinary routes.
pub trait Resources<S>: Sized {
    /// Answers GET requests to the resource's path through its controller and
    /// presenter ([`Get`], [`PresentGet`]), with the whole document: each
    /// resource from the root down is asked, and each view is put in the outlet
    /// of the one above. The first outcome that is not `200` with a view is the
    /// response: its status, and its view in the place of the one that would
    /// have been there. Nothing below it is asked.
    ///
    /// The resource and its ancestors are read from the request's URL first.
    /// If one of them cannot be, because a parameter or the query string does
    /// not parse into its fields, the answer is `400 Bad Request` and no
    /// controller runs.
    ///
    /// # Errors
    ///
    /// If the resource or one of its ancestors is declared so that its URL
    /// cannot be read or printed ([`Misdeclared`]). The app should not start.
    ///
    /// # Panics
    ///
    /// If the path already answers GET requests: axum refuses the route.
    fn get<R>(self) -> Result<Self, Misdeclared>
    where
        R: PresentGet<State = S>,
        R::Parent: Around<S>;

    /// Answers POST requests to the resource's path through its controller and
    /// presenter ([`Post`], [`PresentPost`]). The command runs first. When its
    /// outcome has a view, the resources around are asked as for a GET, and the
    /// view is drawn in their outlet; an outcome with nothing to show, such as
    /// `303`, asks none of them.
    ///
    /// A URL or a body that does not parse is answered `400 Bad Request`, and
    /// no controller runs.
    ///
    /// # Errors
    ///
    /// As for [`get`](Resources::get).
    ///
    /// # Panics
    ///
    /// If the path already answers POST requests: axum refuses the route.
    fn post<R>(self) -> Result<Self, Misdeclared>
    where
        R: PresentPost<State = S>,
        R::Parent: Around<S>;
}

impl<S: Clone + Send + Sync + 'static> Resources<S> for Router<S> {
    fn get<R>(self) -> Result<Self, Misdeclared>
    where
        R: PresentGet<State = S>,
        R::Parent: Around<S>,
    {
        R::check_at_startup(&mut Vec::new())?;
        Ok(self.route(
            &R::route(),
            routing::get(
                |State(state): State<S>,
                 parameters: RawPathParams,
                 RawQuery(query): RawQuery,
                 request: Parts| async move {
                    let at = match R::parse(&url::fields(&parameters, query.as_deref())) {
                        Ok(at) => at,
                        Err(error) => return bad_request(error),
                    };
                    let mut page = Page::new();
                    <R::Parent as ask::Ask<S>>::ask(at.above(), &request, &state, &mut page).await;
                    if page.is_open() {
                        let read_model = R::get(&at, &request, &state).await;
                        page.answer::<R>(<R as PresentGet>::present(&at, read_model, false));
                    }
                    page.into_response()
                },
            ),
        ))
    }

    fn post<R>(self) -> Result<Self, Misdeclared>
    where
        R: PresentPost<State = S>,
        R::Parent: Around<S>,
    {
        R::check_at_startup(&mut Vec::new())?;
        Ok(self.route(
            &R::route(),
            routing::post(
                |State(state): State<S>,
                 parameters: RawPathParams,
                 RawQuery(query): RawQuery,
                 request: Parts,
                 body: Bytes| async move {
                    let at = match R::parse(&url::fields(&parameters, query.as_deref())) {
                        Ok(at) => at,
                        Err(error) => return bad_request(error),
                    };
                    let body = match std::str::from_utf8(&body) {
                        Ok(body) => url::parse::<R::Body>(body),
                        Err(error) => return bad_request(error),
                    };
                    let body = match body {
                        Ok(body) => body,
                        Err(error) => return bad_request(error),
                    };
                    let command_result = R::post(&at, body, &request, &state).await;
                    let outcome = <R as PresentPost>::present(&at, command_result);
                    let mut page = Page::new();
                    if outcome.view.is_some() {
                        <R::Parent as ask::Ask<S>>::ask(at.above(), &request, &state, &mut page)
                            .await;
                    }
                    if page.is_open() {
                        page.answer::<R>(outcome);
                    }
                    page.into_response()
                },
            ),
        ))
    }
}
