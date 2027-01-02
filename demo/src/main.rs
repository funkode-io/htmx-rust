mod clinic;
mod doctor;
mod doctors;
mod failure_page;
mod home;
mod layout;
mod page_number;
mod specialty;
#[cfg(test)]
mod tests;

use std::error::Error;

use axum::Router;
use clinic::Clinic;
use doctor::DoctorUrl;
use doctors::DoctorsUrl;
use failure_page::ClinicFailurePage;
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
    let failure_page = ClinicFailurePage {
        clinic_name: clinic.name(),
    };
    Ok(UrlRoutes::new(failure_page)
        .route_get_to::<HomeUrl>()
        .route_get_to::<DoctorsUrl>()
        .route_get_to::<DoctorUrl>()
        .router()?
        .with_state(clinic)
        .drawing_views_inside_one_another())
}
