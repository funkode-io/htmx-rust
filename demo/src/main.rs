mod clinic;
mod doctor;
mod doctors;
mod home;
mod page_number;
mod specialty;
#[cfg(test)]
mod tests;

use std::error::Error;

use axum::Router;
use clinic::Clinic;
use doctors::DoctorsUrl;
use home::HomeUrl;
use htmx_rust::{DrawViewsInsideOneAnother, UrlRoutes, UrlRoutesAtOnePlace};
use tokio::{net::TcpListener, runtime::Runtime};

fn main() -> Result<(), Box<dyn Error>> {
    Runtime::new()?.block_on(serve(Clinic::seaside()))
}

async fn serve(clinic: Clinic) -> Result<(), Box<dyn Error>> {
    let listener = TcpListener::bind("127.0.0.1:3000").await?;
    axum::serve(listener, router_of(clinic)?).await?;
    Ok(())
}

fn router_of(clinic: Clinic) -> Result<Router, UrlRoutesAtOnePlace> {
    Ok(UrlRoutes::new()
        .route_get_to::<HomeUrl>()
        .route_get_to::<DoctorsUrl>()
        .router()?
        .with_state(clinic)
        .drawing_views_inside_one_another())
}
