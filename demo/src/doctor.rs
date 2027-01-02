use axum::http::request::Parts;
use htmx_rust::{
    Answer, Failure, Get, Html, Outlet, PrintedUrl, Related, Relation, Resource, ResourceUrl,
    ResourceUrlAsText, UrlPattern, View,
};
use maud::html;

use crate::{clinic::Clinic, home::HomeUrl, specialty::Specialty};

pub struct DoctorUrl {
    doctor: u64,
}

impl ResourceUrl for DoctorUrl {
    type Parameters = (u64,);

    const URL_PATTERN: UrlPattern<Self::Parameters> =
        UrlPattern::ROOT.segment("doctors").parameter::<u64>();

    fn from_parameters((doctor,): Self::Parameters) -> Self {
        Self { doctor }
    }

    fn parameters(&self) -> (&u64,) {
        (&self.doctor,)
    }
}

impl Get for DoctorUrl {
    type State = Clinic;
    type Resource = Doctor;
    type View = DoctorView;

    async fn get(self, _request: &Parts, clinic: &Clinic) -> Result<Doctor, Failure> {
        Ok(clinic.find_doctor(self.doctor).await?)
    }

    fn present(doctor: Doctor) -> Answer<DoctorView> {
        Answer::ok(DoctorView(doctor))
    }
}

#[derive(Clone, Copy)]
pub struct Doctor {
    pub doctor: u64,
    pub name: &'static str,
    pub specialty: Specialty,
}

impl Doctor {
    pub const fn new(doctor: u64, name: &'static str, specialty: Specialty) -> Self {
        Self {
            doctor,
            name,
            specialty,
        }
    }
}

impl Related for Doctor {
    fn get_related_url(&self, relation: Relation) -> Option<PrintedUrl> {
        match relation {
            Relation::UP => Some(HomeUrl.printed()),
            _ => None,
        }
    }
}

impl Resource for Doctor {
    type CanonicalUrl = DoctorUrl;

    fn canonical_url(&self) -> DoctorUrl {
        DoctorUrl {
            doctor: self.doctor,
        }
    }
}

pub struct DoctorView(Doctor);

impl View for DoctorView {
    fn title(&self) -> String {
        self.0.name.to_owned()
    }

    fn draw(&self, _outlet: &Outlet) -> Html {
        let doctor = &self.0;
        html! {
            h1 { (doctor.name) }
            p { (doctor.specialty.name()) }
        }
        .into()
    }
}
