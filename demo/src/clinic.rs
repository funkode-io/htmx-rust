use htmx_rust::actionable_error::Error;

use crate::{
    doctor::Doctor,
    doctors::{DoctorsFound, DoctorsSearch},
    home::Home,
    specialty::Specialty::{self, Cardiology, Dermatology, Paediatrics},
};

pub const DOCTORS_ON_A_PAGE: usize = 3;

#[derive(Clone)]
pub struct Clinic {
    name: &'static str,
    doctors: &'static [Doctor],
}

impl Clinic {
    pub fn seaside() -> Self {
        Self::with_doctors("Seaside Clinic", &DOCTORS_OF_SEASIDE)
    }

    pub fn with_doctors(name: &'static str, doctors: &'static [Doctor]) -> Self {
        Self { name, doctors }
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    pub async fn home(&self) -> Home {
        Home {
            clinic: self.name,
            specialties: &Specialty::ALL,
        }
    }

    pub async fn find_doctor(&self, doctor: u64) -> Result<Doctor, Error> {
        self.doctors
            .iter()
            .find(|of_the_clinic| of_the_clinic.doctor == doctor)
            .copied()
            .ok_or_else(|| {
                Error::not_found(format!("doctor {doctor} was not found"))
                    .with_operation("find_doctor")
            })
    }

    pub async fn find_doctors(&self, search: DoctorsSearch) -> DoctorsFound {
        let mut from_its_page_on = self
            .doctors
            .iter()
            .filter(|doctor| {
                search
                    .specialty
                    .is_none_or(|specialty| doctor.specialty == specialty)
            })
            .skip(search.page.pages_before().saturating_mul(DOCTORS_ON_A_PAGE));
        let doctors = from_its_page_on
            .by_ref()
            .take(DOCTORS_ON_A_PAGE)
            .copied()
            .collect();
        DoctorsFound {
            searched: search,
            doctors,
            more_follow: from_its_page_on.next().is_some(),
        }
    }
}

const DOCTORS_OF_SEASIDE: [Doctor; 8] = [
    Doctor::new(1, "Amal Haddad", Cardiology),
    Doctor::new(2, "Bruno Costa", Dermatology),
    Doctor::new(3, "Chen Wei", Paediatrics),
    Doctor::new(4, "Dana Novak", Cardiology),
    Doctor::new(5, "Elif Kaya", Dermatology),
    Doctor::new(6, "Farah Khan", Cardiology),
    Doctor::new(7, "Goran Petrov", Dermatology),
    Doctor::new(8, "Hana Sato", Cardiology),
];
