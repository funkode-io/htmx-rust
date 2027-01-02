#![doc = include_str!("../README.md")]

mod answer;
mod const_list;
mod failure;
mod failure_page;
mod get;
mod html;
mod related;
mod relation;
mod resource;
mod url;
mod url_parameter;
mod url_path_segment;
mod url_pattern;
mod url_query;
mod url_routes;
mod view;
mod way_up;

pub use actionable_error;
pub use answer::Answer;
pub use failure::{Failure, PublicFailure};
pub use failure_page::FailurePage;
pub use get::Get;
pub use html::Html;
pub use related::Related;
pub use relation::Relation;
pub use resource::Resource;
pub use url::{PrintedUrl, ResourceUrl, ResourceUrlAsText};
pub use url_parameter::{UrlParameter, UrlParameterOrOptionOfOne, UrlParameterText, UrlParameters};
pub use url_pattern::UrlPattern;
pub use url_routes::{UrlRoutes, UrlRoutesAtOnePlace};
pub use view::{Outlet, View};
pub use way_up::{DrawViewsInsideOneAnother, MOST_VIEWS_ONE_INSIDE_ANOTHER};
