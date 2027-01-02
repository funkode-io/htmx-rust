mod answered;
mod clinic_failure_page;

use std::sync::{Arc, Mutex};

use answered::answered;
use axum::{
    Router,
    body::{Body, Bytes, to_bytes},
    http::{
        Request, StatusCode,
        header::{CONTENT_TYPE, LOCATION},
        request::Parts,
    },
    response::Response,
};
use clinic_failure_page::ClinicFailurePage;
use htmx_rust::{
    Answer, Failure, Get, Html, Outlet, Related, Resource, ResourceUrl, ResourceUrlAsText,
    UrlPattern, UrlRoutes, View,
};
use proptest::prelude::*;
use tower::ServiceExt;

const NO_DOCTOR: [u64; 0] = [];

#[derive(Clone)]
struct Clinic {
    name: &'static str,
    doctors_asked_for: Arc<Mutex<Vec<u64>>>,
}

impl Clinic {
    fn seaside() -> Self {
        Self {
            name: "Seaside",
            doctors_asked_for: Arc::default(),
        }
    }

    fn ask_for_doctor(&self, number: u64) -> Doctor {
        self.doctors_asked_for.lock().unwrap().push(number);
        Doctor { number }
    }

    fn doctors_asked_for(&self) -> Vec<u64> {
        self.doctors_asked_for.lock().unwrap().clone()
    }
}

struct Home {
    clinic: &'static str,
}

impl Related for Home {}

impl Resource for Home {
    type CanonicalUrl = HomeUrl;

    fn canonical_url(&self) -> HomeUrl {
        HomeUrl
    }
}

struct HomeView(Home);

impl View for HomeView {
    fn title(&self) -> String {
        self.0.clinic.to_string()
    }

    fn draw(&self, _outlet: &Outlet) -> Html {
        Html::trusted(format!("<h1>{}</h1>", self.0.clinic))
    }
}

macro_rules! a_url_type_with_no_parameter_at {
    ($url_type:ident, $pattern:expr) => {
        struct $url_type;

        impl ResourceUrl for $url_type {
            type Parameters = ();

            const URL_PATTERN: UrlPattern = $pattern;

            fn from_parameters((): ()) -> Self {
                Self
            }

            fn parameters(&self) {}
        }
    };
}

a_url_type_with_no_parameter_at!(HomeUrl, UrlPattern::ROOT);

impl Get for HomeUrl {
    type State = Clinic;
    type Resource = Home;
    type View = HomeView;

    async fn get(self, _request: &Parts, clinic: &Clinic) -> Result<Home, Failure> {
        Ok(Home {
            clinic: clinic.name,
        })
    }

    fn present(home: Home) -> Answer<HomeView> {
        Answer::ok(HomeView(home))
    }
}

macro_rules! a_url_type_answered_as_the_home_at {
    ($url_type:ident, $pattern:expr) => {
        a_url_type_with_no_parameter_at!($url_type, $pattern);

        impl Get for $url_type {
            type State = Clinic;
            type Resource = Home;
            type View = HomeView;

            async fn get(self, request: &Parts, clinic: &Clinic) -> Result<Home, Failure> {
                HomeUrl.get(request, clinic).await
            }

            fn present(home: Home) -> Answer<HomeView> {
                HomeUrl::present(home)
            }
        }
    };
}

a_url_type_answered_as_the_home_at!(SecondHomeUrl, UrlPattern::ROOT);
a_url_type_answered_as_the_home_at!(
    NewDoctorUrl,
    UrlPattern::ROOT.segment("doctors").segment("new")
);
a_url_type_answered_as_the_home_at!(OpeningHoursUrl, UrlPattern::ROOT.segment(":opening-hours"));
a_url_type_answered_as_the_home_at!(ThreeSpacesUrl, UrlPattern::ROOT.segment("   "));

struct Doctor {
    number: u64,
}

impl Related for Doctor {}

impl Resource for Doctor {
    type CanonicalUrl = DoctorUrl;

    fn canonical_url(&self) -> DoctorUrl {
        DoctorUrl {
            doctor: self.number,
        }
    }
}

struct DoctorView(Doctor);

impl View for DoctorView {
    fn title(&self) -> String {
        format!("Doctor {}", self.0.number)
    }

    fn draw(&self, _outlet: &Outlet) -> Html {
        Html::trusted(format!("<h1>Doctor {}</h1>", self.0.number))
    }
}

macro_rules! a_url_type_answered_as_the_doctor_of_its_parameter_at {
    ($url_type:ident, $parameter:ty, $pattern:expr) => {
        struct $url_type {
            doctor: $parameter,
        }

        impl ResourceUrl for $url_type {
            type Parameters = ($parameter,);

            const URL_PATTERN: UrlPattern<Self::Parameters> = $pattern;

            fn from_parameters((doctor,): Self::Parameters) -> Self {
                Self { doctor }
            }

            fn parameters(&self) -> (&$parameter,) {
                (&self.doctor,)
            }
        }

        impl Get for $url_type {
            type State = Clinic;
            type Resource = Doctor;
            type View = DoctorView;

            async fn get(self, _request: &Parts, clinic: &Clinic) -> Result<Doctor, Failure> {
                Ok(clinic.ask_for_doctor(self.doctor.into()))
            }

            fn present(doctor: Doctor) -> Answer<DoctorView> {
                Answer::ok(DoctorView(doctor))
            }
        }
    };
}

a_url_type_answered_as_the_doctor_of_its_parameter_at!(
    DoctorUrl,
    u64,
    UrlPattern::ROOT.segment("doctors").parameter::<u64>()
);
a_url_type_answered_as_the_doctor_of_its_parameter_at!(
    SurgeonUrl,
    u64,
    UrlPattern::ROOT.segment("doctors").parameter::<u64>()
);
const DOCTOR_ON_DUTY: u64 = 7;

a_url_type_with_no_parameter_at!(DoctorOnDutyUrl, UrlPattern::ROOT.segment("doctor-on-duty"));

struct LinkToDoctorView(Doctor);

impl View for LinkToDoctorView {
    fn title(&self) -> String {
        format!("Doctor {}", self.0.number)
    }

    fn draw(&self, _outlet: &Outlet) -> Html {
        Html::trusted(format!(
            "<a href=\"{}\">Doctor {}</a>",
            self.0.canonical_url().printed(),
            self.0.number
        ))
    }
}

impl Get for DoctorOnDutyUrl {
    type State = Clinic;
    type Resource = Doctor;
    type View = LinkToDoctorView;

    async fn get(self, _request: &Parts, clinic: &Clinic) -> Result<Doctor, Failure> {
        Ok(clinic.ask_for_doctor(DOCTOR_ON_DUTY))
    }

    fn present(doctor: Doctor) -> Answer<LinkToDoctorView> {
        Answer::ok(LinkToDoctorView(doctor))
    }
}

fn app_that_answers<U: Get<State = Clinic> + 'static>(clinic: &Clinic) -> Router {
    UrlRoutes::new(ClinicFailurePage)
        .route_get_to::<U>()
        .router()
        .unwrap()
        .with_state(clinic.clone())
}

async fn answer_of_get(app: &Router, path: &str) -> Response {
    let request = Request::get(path).body(Body::empty()).unwrap();
    app.clone().oneshot(request).await.unwrap()
}

async fn body_of(response: Response) -> Bytes {
    to_bytes(response.into_body(), usize::MAX).await.unwrap()
}

fn location(response: &Response) -> &str {
    response.headers().get(LOCATION).unwrap().to_str().unwrap()
}

#[tokio::test]
async fn get_at_a_url_answers_200_with_the_html_its_view_draws() {
    let clinic = Clinic::seaside();
    let app = app_that_answers::<HomeUrl>(&clinic);

    let response = answer_of_get(&app, "/").await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers().get(CONTENT_TYPE).unwrap(),
        "text/html; charset=utf-8"
    );
    assert_eq!(body_of(response).await, "<h1>Seaside</h1>");
}

#[tokio::test]
async fn a_view_links_to_the_canonical_url_of_a_resource_found_at_another_url() {
    let app = app_that_answers::<DoctorOnDutyUrl>(&Clinic::seaside());

    let response = answer_of_get(&app, "/doctor-on-duty").await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        body_of(response).await,
        format!("<a href=\"/doctors/{DOCTOR_ON_DUTY}\">Doctor {DOCTOR_ON_DUTY}</a>")
    );
}

#[tokio::test]
async fn no_header_of_the_answer_holds_the_canonical_url_of_a_resource_found_at_another_url() {
    let app = app_that_answers::<DoctorOnDutyUrl>(&Clinic::seaside());

    let response = answer_of_get(&app, "/doctor-on-duty").await;

    let canonical_url = format!("/doctors/{DOCTOR_ON_DUTY}");
    for (name, value) in response.headers() {
        assert!(
            !value.to_str().unwrap().contains(&canonical_url),
            "{name}: {value:?}"
        );
    }
}

#[test]
fn two_url_types_that_answer_get_at_one_path_are_an_error_that_names_both_and_their_lines() {
    let first_line = line!() + 1;
    let routes = UrlRoutes::new(ClinicFailurePage).route_get_to::<HomeUrl>();
    let second_line = line!() + 1;
    let router = routes.route_get_to::<SecondHomeUrl>().router();

    let error = router.unwrap_err().to_string();

    assert!(
        error.starts_with(&format!(
            "two URL types answer GET at one place, which axum refuses: `get::HomeUrl` at `/` (tests/get.rs:{first_line}:"
        )),
        "{error}"
    );
    assert!(
        error.contains(&format!(
            " and `get::SecondHomeUrl` at `/` (tests/get.rs:{second_line}:"
        )),
        "{error}"
    );
}

#[test]
fn router_is_an_error_only_when_a_path_repeats_and_names_the_first_two_added() {
    assert!(
        UrlRoutes::<Clinic, _>::new(ClinicFailurePage)
            .router()
            .is_ok()
    );
    assert!(
        UrlRoutes::new(ClinicFailurePage)
            .route_get_to::<HomeUrl>()
            .router()
            .is_ok()
    );

    let routes = UrlRoutes::new(ClinicFailurePage).route_get_to::<HomeUrl>();
    let router = routes
        .route_get_to::<HomeUrl>()
        .route_get_to::<SecondHomeUrl>()
        .router();

    let error = router.unwrap_err().to_string();
    assert!(error.contains("`get::HomeUrl` at `/`"), "{error}");
    assert!(!error.contains("SecondHomeUrl"), "{error}");
}

#[tokio::test]
async fn a_text_segment_of_only_spaces_is_a_route_answered_at_its_escaped_text() {
    let app = app_that_answers::<ThreeSpacesUrl>(&Clinic::seaside());

    let printed_path = ThreeSpacesUrl.printed().to_string();
    assert_eq!(printed_path, "/%20%20%20");
    assert_eq!(
        answer_of_get(&app, &printed_path).await.status(),
        StatusCode::OK
    );
    assert_eq!(
        answer_of_get(&app, "/").await.status(),
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn a_text_segment_that_starts_with_a_colon_is_answered_at_that_text() {
    let app = app_that_answers::<OpeningHoursUrl>(&Clinic::seaside());

    assert_eq!(
        answer_of_get(&app, "/:opening-hours").await.status(),
        StatusCode::OK
    );
    assert_eq!(
        answer_of_get(&app, "/doctors").await.status(),
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn get_at_a_path_with_a_parameter_calls_the_controller_with_the_url_read_from_it() {
    let clinic = Clinic::seaside();
    let app = app_that_answers::<DoctorUrl>(&clinic);

    let response = answer_of_get(&app, "/doctors/7").await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_of(response).await, "<h1>Doctor 7</h1>");
    assert_eq!(clinic.doctors_asked_for(), [7]);
}

#[tokio::test]
async fn another_spelling_of_a_url_answers_308_to_the_one_it_prints_and_calls_no_use_case() {
    let clinic = Clinic::seaside();
    let app = app_that_answers::<DoctorUrl>(&clinic);

    for another_spelling in ["/doctors/007", "/doctors/%37", "/doctors/+7"] {
        let response = answer_of_get(&app, another_spelling).await;

        assert_eq!(
            response.status(),
            StatusCode::PERMANENT_REDIRECT,
            "{another_spelling}"
        );
        assert_eq!(location(&response), "/doctors/7", "{another_spelling}");
    }
    assert_eq!(clinic.doctors_asked_for(), NO_DOCTOR);
}

#[tokio::test]
async fn the_redirect_to_the_printed_url_keeps_the_query_of_the_request() {
    let app = app_that_answers::<DoctorUrl>(&Clinic::seaside());

    let response = answer_of_get(&app, "/doctors/007?tab=notes&page=2").await;

    assert_eq!(response.status(), StatusCode::PERMANENT_REDIRECT);
    assert_eq!(location(&response), "/doctors/7?tab=notes&page=2");
}

#[tokio::test]
async fn a_path_that_does_not_read_as_a_url_of_its_route_answers_404_and_calls_no_use_case() {
    let clinic = Clinic::seaside();
    let app = app_that_answers::<DoctorUrl>(&clinic);

    for path in [
        "/doctors/seven",
        "/doctors/-7",
        "/doctors/%FF",
        "/doctors/..",
    ] {
        let response = answer_of_get(&app, path).await;

        assert_eq!(response.status(), StatusCode::NOT_FOUND, "{path}");
    }
    assert_eq!(clinic.doctors_asked_for(), NO_DOCTOR);
}

#[test]
fn two_url_types_with_a_parameter_at_one_place_are_an_error_that_names_both_and_their_lines() {
    let first_line = line!() + 1;
    let routes = UrlRoutes::new(ClinicFailurePage).route_get_to::<DoctorUrl>();
    let second_line = line!() + 1;
    let router = routes.route_get_to::<SurgeonUrl>().router();

    let error = router.unwrap_err().to_string();

    assert!(
        error.starts_with(&format!(
            "two URL types answer GET at one place, which axum refuses: `get::DoctorUrl` at `/doctors/{{u64}}` (tests/get.rs:{first_line}:"
        )),
        "{error}"
    );
    assert!(
        error.contains(&format!(
            " and `get::SurgeonUrl` at `/doctors/{{u64}}` (tests/get.rs:{second_line}:"
        )),
        "{error}"
    );
}

#[tokio::test]
async fn a_path_axum_routes_to_no_url_type_answers_the_404_of_axum_though_it_reads_as_a_url() {
    let clinic = Clinic::seaside();
    let app = app_that_answers::<DoctorUrl>(&clinic);

    for path in ["/%64octors/7", "/doctors/7/"] {
        let response = answer_of_get(&app, path).await;

        assert_eq!(response.status(), StatusCode::NOT_FOUND, "{path}");
    }
    assert_eq!(clinic.doctors_asked_for(), NO_DOCTOR);
}

#[tokio::test]
async fn a_text_segment_beside_a_parameter_is_no_error_and_both_url_types_answer() {
    let clinic = Clinic::seaside();
    let app = UrlRoutes::new(ClinicFailurePage)
        .route_get_to::<DoctorUrl>()
        .route_get_to::<NewDoctorUrl>()
        .router()
        .unwrap()
        .with_state(clinic.clone());

    for path in ["/doctors/new", "/doctors/7"] {
        assert_eq!(
            answer_of_get(&app, path).await.status(),
            StatusCode::OK,
            "{path}"
        );
    }
    assert_eq!(clinic.doctors_asked_for(), [7]);
}

fn another_spelling_of(doctor: u64) -> impl Strategy<Value = String> {
    let digits = doctor.to_string().chars().collect::<Vec<_>>();
    let each_digit_escaped_or_not = prop::collection::vec(any::<bool>(), digits.len());
    (0_usize..4, each_digit_escaped_or_not)
        .prop_filter(
            "the printed spelling has no zero before it and no digit escaped",
            |(zeros_before, escaped)| *zeros_before > 0 || escaped.contains(&true),
        )
        .prop_map(move |(zeros_before, escaped)| {
            let written_digits = digits
                .iter()
                .zip(escaped)
                .map(|(digit, escaped)| match escaped {
                    true => format!("%{:02X}", u32::from(*digit)),
                    false => digit.to_string(),
                })
                .collect::<String>();
            format!("/doctors/{}{written_digits}", "0".repeat(zeros_before))
        })
}

proptest! {
    #[test]
    fn another_spelling_of_a_url_answers_one_308_to_the_spelling_that_answers_200(
        (doctor, another_spelling) in any::<u64>()
            .prop_flat_map(|doctor| (Just(doctor), another_spelling_of(doctor))),
    ) {
        let clinic = Clinic::seaside();
        let app = app_that_answers::<DoctorUrl>(&clinic);
        let printed_url = format!("/doctors/{doctor}");

        let response = answered(answer_of_get(&app, &another_spelling));

        prop_assert_eq!(response.status(), StatusCode::PERMANENT_REDIRECT);
        prop_assert_eq!(location(&response), &printed_url);
        prop_assert_eq!(clinic.doctors_asked_for(), NO_DOCTOR);
        let response = answered(answer_of_get(&app, &printed_url));
        prop_assert_eq!(response.status(), StatusCode::OK);
        prop_assert_eq!(clinic.doctors_asked_for(), [doctor]);
    }
}
