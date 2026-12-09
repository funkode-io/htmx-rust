use std::{
    any::type_name,
    error::Error,
    fmt::{self, Write},
    ops::ControlFlow,
    panic::Location,
};

use axum::{
    Router,
    extract::{Request, State},
    http::{StatusCode, request::Parts},
    response::{IntoResponse, Redirect, Response},
    routing::{self, MethodRouter},
};

use crate::{
    Get, Related, Relation, ResourceUrlAsText, UrlParameters, url::path_text,
    url_pattern::UrlPatternTheCompilerAccepts, way_up::answer_drawn_by,
};

/// The routes of the URL types an app answers, from which the library builds the app's router.
pub struct UrlRoutes<S> {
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

impl<S> UrlRoutes<S>
where
    S: Clone + Send + Sync + 'static,
{
    pub fn new() -> Self {
        Self { routes: Vec::new() }
    }

    /// GET at a URL of `U` is answered by the controller and the presenter of `U`, with what
    /// their view draws.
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
            method_router: routing::get(answer_get::<U>),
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

impl<S> Default for UrlRoutes<S>
where
    S: Clone + Send + Sync + 'static,
{
    fn default() -> Self {
        Self::new()
    }
}

/// A path as axum writes one: each parameter of a segment is its place among them between
/// braces, so two paths that are the same but for the types of their parameters and for their
/// query parameters are written the same.
fn axum_path<Parameters>(pattern: &UrlPatternTheCompilerAccepts<Parameters>) -> String {
    fmt::from_fn(|output| {
        let mut parameters_of_segments_written_so_far = 0_usize;
        pattern.write_path_with_each_parameter_written_by(output, &mut |_position, output| {
            let place_among_the_parameters_of_segments = parameters_of_segments_written_so_far;
            parameters_of_segments_written_so_far =
                parameters_of_segments_written_so_far.saturating_add(1);
            write!(output, "{{{place_among_the_parameters_of_segments}}}")
        })
    })
    .to_string()
}

/// A path as an error shows it: the name of the type of each parameter between braces.
fn path_with_the_type_of_each_parameter<Parameters: UrlParameters>(
    pattern: &UrlPatternTheCompilerAccepts<Parameters>,
) -> String {
    fmt::from_fn(|output| {
        pattern.write_path_with_each_parameter_written_by(output, &mut |position, output| {
            output.write_char('{')?;
            Parameters::write_type_name_of_parameter_at(position, output)?;
            output.write_char('}')
        })
    })
    .to_string()
}

/// Answers GET at a path axum routed to `U` with what the controller and the presenter of `U`
/// give, unless the library answers before them.
async fn answer_get<U: Get>(State(state): State<U::State>, request: Request) -> Response {
    let (mut request, _body) = request.into_parts();
    let url = match url_or_answer_before_the_controller::<U>(&request) {
        ControlFlow::Continue(url) => url,
        ControlFlow::Break(answer_before_the_controller) => return answer_before_the_controller,
    };
    let resource = url.get(&request, &state).await;
    let up_url = resource.get_related_url(Relation::UP);
    answer_drawn_by(&U::present(resource).into_view(), up_url, &mut request)
}

/// The URL of `U` the request asks for, when its path is the text that URL prints. Otherwise
/// the library answers: `404` when the path and the query do not read as a URL of `U`, and
/// `308` to the path the URL prints when the path is another spelling of it, or `500` when a
/// parameter of that path fails to print. The query is left as the request wrote it.
fn url_or_answer_before_the_controller<U: Get>(request: &Parts) -> ControlFlow<Response, U> {
    let path = request.uri.path();
    let query = request.uri.query();
    let Some(url) = U::from_path_and_query(path, query) else {
        return ControlFlow::Break(StatusCode::NOT_FOUND.into_response());
    };
    if url.prints_its_path_as(path) {
        return ControlFlow::Continue(url);
    }
    let mut printed_path_and_query_as_sent = String::new();
    let printed = match query {
        Some(query) => write!(
            printed_path_and_query_as_sent,
            "{}?{query}",
            path_text(&url)
        ),
        None => write!(printed_path_and_query_as_sent, "{}", path_text(&url)),
    };
    ControlFlow::Break(match printed {
        Ok(()) => Redirect::permanent(&printed_path_and_query_as_sent).into_response(),
        Err(fmt::Error) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    })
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
