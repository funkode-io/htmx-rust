use std::{any::type_name, error::Error, fmt, ops::ControlFlow, panic::Location, sync::Arc};

use axum::{
    Router,
    extract::{Request, State},
    http::{StatusCode, request::Parts},
    response::{IntoResponse, Redirect, Response},
    routing::{self, MethodRouter},
};

use crate::{
    FailurePage, Get, Related, Relation, ResourceUrlAsText, UrlParameters, failure_page,
    url_pattern::UrlPatternTheCompilerAccepts, way_up::answer_drawn_by,
};

/// The routes of the URL types an app answers, from which the library builds the app's router.
pub struct UrlRoutes<S, F> {
    failure_page: Arc<F>,
    routes: Vec<UrlRouteGivenToAxum<S>>,
}

/// A URL type the app answers: its path, with the type of each parameter where the parameter
/// goes, and the line of the app that added it.
#[derive(Debug, Clone)]
struct UrlRoute {
    url_type_name: &'static str,
    path: String,
    source_location: &'static Location<'static>,
}

struct UrlRouteGivenToAxum<S> {
    route: UrlRoute,
    axum_path: String,
    method_router: MethodRouter<S>,
}

impl<S, F> UrlRoutes<S, F>
where
    S: Clone + Send + Sync + 'static,
    F: FailurePage,
{
    /// No route yet, and the one page every failure of a use case at these routes is drawn in.
    ///
    /// `ClinicFailurePage` is the [`FailurePage`] the app wrote:
    ///
    /// ```
    /// use axum::Router;
    /// use htmx_rust::{UrlRoutes, UrlRoutesAtOnePlace};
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
    /// # fn main() -> Result<(), UrlRoutesAtOnePlace> {
    /// let app: Router = UrlRoutes::new(ClinicFailurePage).router()?.with_state(());
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// The library has no failure page of its own, and an app that gives none does not
    /// compile:
    ///
    /// ```compile_fail,E0061
    /// use axum::Router;
    /// use htmx_rust::{UrlRoutes, UrlRoutesAtOnePlace};
    ///
    /// # fn main() -> Result<(), UrlRoutesAtOnePlace> {
    /// let app: Router = UrlRoutes::new().router()?.with_state(());
    /// # Ok(())
    /// # }
    /// ```
    pub fn new(failure_page: F) -> Self {
        Self {
            failure_page: Arc::new(failure_page),
            routes: Vec::new(),
        }
    }

    /// GET at a URL of `U` is answered by the controller and the presenter of `U`, with what
    /// their view draws. When the use case of the controller fails, it is answered the status
    /// of the kind of its error ([`Failure::status_code`](crate::Failure::status_code)), with
    /// the failure drawn in the failure page of these routes and nothing of any other view.
    ///
    /// If the use case's result gives an `up`, that view is drawn inside the view at the `up`
    /// URL. [`drawing_views_inside_one_another`](crate::DrawViewsInsideOneAnother), the last
    /// call the app makes on its router, does this; without it, a result that gives an `up` is
    /// answered `500`.
    ///
    /// Which route answers a request that two could is axum's to say, not the library's.
    #[track_caller]
    pub fn route_get_to<U>(mut self) -> Self
    where
        U: Get<State = S> + 'static,
    {
        let pattern = UrlPatternTheCompilerAccepts::of::<U>();
        self.routes.push(UrlRouteGivenToAxum {
            route: UrlRoute {
                url_type_name: type_name::<U>(),
                path: path_with_the_type_of_each_parameter(&pattern),
                source_location: Location::caller(),
            },
            axum_path: axum_path(&pattern),
            method_router: routing::get({
                let failure_page = Arc::clone(&self.failure_page);
                move |State(state): State<S>, request: Request| {
                    answer_get::<U, F>(failure_page, state, request)
                }
            }),
        });
        self
    }

    /// A plain axum router that answers at every route added.
    ///
    /// What axum would refuse with a panic is returned as an error that names the URL types
    /// and the lines that added them.
    pub fn router(self) -> Result<Router<S>, UrlRoutesAtOnePlace> {
        let mut router = Router::new().without_v07_checks();
        let mut routed = Vec::<(String, UrlRoute)>::new();
        for UrlRouteGivenToAxum {
            route,
            axum_path,
            method_router,
        } in self.routes
        {
            if let Some((_, first)) = routed
                .iter()
                .find(|(earlier_axum_path, _)| *earlier_axum_path == axum_path)
            {
                return Err(UrlRoutesAtOnePlace {
                    first: first.clone(),
                    second: route,
                });
            }
            router = router.route(&axum_path, method_router);
            routed.push((axum_path, route));
        }
        Ok(router)
    }
}

/// A path as axum writes one: each parameter of a segment is its place among them between
/// braces, so two paths that are the same but for the types of their parameters and for their
/// query parameters are written the same.
fn axum_path<Parameters>(pattern: &UrlPatternTheCompilerAccepts<Parameters>) -> String {
    let mut path = String::new();
    let mut parameters_of_segments_written_so_far = 0_usize;
    pattern.write_path_with_each_parameter_written_by(&mut path, &mut |_position, path| {
        path.push('{');
        path.push_str(&parameters_of_segments_written_so_far.to_string());
        path.push('}');
        parameters_of_segments_written_so_far =
            parameters_of_segments_written_so_far.saturating_add(1);
    });
    path
}

/// A path as an error shows it: the name of the type of each parameter between braces.
fn path_with_the_type_of_each_parameter<Parameters: UrlParameters>(
    pattern: &UrlPatternTheCompilerAccepts<Parameters>,
) -> String {
    let mut path = String::new();
    pattern.write_path_with_each_parameter_written_by(&mut path, &mut |position, path| {
        path.push('{');
        path.push_str(Parameters::type_name_of_parameter_at(position).unwrap_or_default());
        path.push('}');
    });
    path
}

/// Answers GET at a path axum routed to `U` with what the controller and the presenter of `U`
/// give, unless the library answers before them. A failure of the controller's use case is
/// answered with its status, drawn in `failure_page`.
async fn answer_get<U: Get, F: FailurePage>(
    failure_page: Arc<F>,
    state: U::State,
    request: Request,
) -> Response {
    let (mut request, _body) = request.into_parts();
    let url = match url_or_answer_before_the_controller::<U>(&request) {
        ControlFlow::Continue(url) => url,
        ControlFlow::Break(answer_before_the_controller) => return answer_before_the_controller,
    };
    match url.get(&request, &state).await {
        Ok(resource) => {
            let up_url = resource.get_related_url(Relation::UP);
            answer_drawn_by(&U::present(resource).into_view(), up_url, &mut request)
        }
        Err(failure) => failure_page::answer_drawn_in(failure_page.as_ref(), failure),
    }
}

/// The URL of `U` the request asks for, when its path is the text that URL prints. Otherwise
/// the library answers: `404` when the path and the query do not read as a URL of `U`, and
/// `308` to the path the URL prints when the path is another spelling of it. The query is left
/// as the request wrote it.
fn url_or_answer_before_the_controller<U: Get>(request: &Parts) -> ControlFlow<Response, U> {
    let path = request.uri.path();
    let query = request.uri.query();
    let Some(url) = U::from_path_and_query(path, query) else {
        return ControlFlow::Break(StatusCode::NOT_FOUND.into_response());
    };
    let mut path_the_url_prints = String::new();
    UrlPatternTheCompilerAccepts::of::<U>().write_path(&url.parameters(), &mut path_the_url_prints);
    if path_the_url_prints == path {
        return ControlFlow::Continue(url);
    }
    let mut path_the_url_prints_and_query_of_the_request = path_the_url_prints;
    if let Some(query) = query {
        path_the_url_prints_and_query_of_the_request.push('?');
        path_the_url_prints_and_query_of_the_request.push_str(query);
    }
    ControlFlow::Break(
        Redirect::permanent(&path_the_url_prints_and_query_of_the_request).into_response(),
    )
}

/// Two routes answer GET at one place, which axum refuses: their paths are the same but for
/// the types of their parameters.
#[derive(Debug)]
pub struct UrlRoutesAtOnePlace {
    first: UrlRoute,
    second: UrlRoute,
}

impl fmt::Display for UrlRoutesAtOnePlace {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "two URL types answer GET at one place, which axum refuses: {} and {}",
            self.first, self.second
        )
    }
}

impl fmt::Display for UrlRoute {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "`{}` at `{}` ({})",
            self.url_type_name, self.path, self.source_location
        )
    }
}

impl Error for UrlRoutesAtOnePlace {}
