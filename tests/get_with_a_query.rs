mod answered;
mod clinic_failure_page;

use std::sync::{Arc, Mutex};

use answered::answered;
use axum::{
    Router,
    body::{Body, Bytes, to_bytes},
    http::{Request, StatusCode, header::LOCATION, request::Parts},
    response::Response,
};
use clinic_failure_page::ClinicFailurePage;
use htmx_rust::{
    Answer, Failure, Get, Html, Outlet, Related, Resource, ResourceUrl, ResourceUrlAsText,
    UrlPattern, UrlRoutes, View,
};
use proptest::prelude::*;
use tower::ServiceExt;

const NO_SEARCH: [DoctorAppointmentsUrl; 0] = [];

#[derive(Clone, Default)]
struct Clinic {
    appointments_searched_for: Arc<Mutex<Vec<DoctorAppointmentsUrl>>>,
    queries_of_the_requests: Arc<Mutex<Vec<Option<String>>>>,
}

impl Clinic {
    fn search_appointments(&self, search: &DoctorAppointmentsUrl) {
        self.appointments_searched_for
            .lock()
            .unwrap()
            .push(search.clone());
    }

    fn appointments_searched_for(&self) -> Vec<DoctorAppointmentsUrl> {
        self.appointments_searched_for.lock().unwrap().clone()
    }

    fn keep_the_query_of(&self, request: &Parts) {
        self.queries_of_the_requests
            .lock()
            .unwrap()
            .push(request.uri.query().map(str::to_owned));
    }

    fn queries_of_the_requests(&self) -> Vec<Option<String>> {
        self.queries_of_the_requests.lock().unwrap().clone()
    }
}

#[derive(Debug, Clone, PartialEq)]
struct DoctorAppointmentsUrl {
    doctor: u64,
    patient: Option<String>,
    page: Option<u64>,
}

impl ResourceUrl for DoctorAppointmentsUrl {
    type Parameters = (u64, Option<String>, Option<u64>);

    const URL_PATTERN: UrlPattern<Self::Parameters> = UrlPattern::ROOT
        .segment("doctors")
        .parameter::<u64>()
        .segment("appointments")
        .query_parameter::<Option<String>>("patient")
        .query_parameter::<Option<u64>>("page");

    fn from_parameters((doctor, patient, page): Self::Parameters) -> Self {
        Self {
            doctor,
            patient,
            page,
        }
    }

    fn parameters(&self) -> (&u64, &Option<String>, &Option<u64>) {
        (&self.doctor, &self.patient, &self.page)
    }
}

fn appointments_of_doctor_7(patient: Option<&str>, page: Option<u64>) -> DoctorAppointmentsUrl {
    DoctorAppointmentsUrl {
        doctor: 7,
        patient: patient.map(str::to_owned),
        page,
    }
}

struct AppointmentsFound {
    search: DoctorAppointmentsUrl,
}

impl Related for AppointmentsFound {}

impl Resource for AppointmentsFound {
    type CanonicalUrl = DoctorAppointmentsUrl;

    fn canonical_url(&self) -> DoctorAppointmentsUrl {
        self.search.clone()
    }
}

struct AppointmentsFoundView(AppointmentsFound);

impl View for AppointmentsFoundView {
    fn title(&self) -> String {
        "Appointments".to_owned()
    }

    fn draw(&self, _outlet: &Outlet) -> Html {
        Html::trusted(format!("<p>{}</p>", self.0.canonical_url().printed()))
    }
}

impl Get for DoctorAppointmentsUrl {
    type State = Clinic;
    type Resource = AppointmentsFound;
    type View = AppointmentsFoundView;

    async fn get(self, request: &Parts, clinic: &Clinic) -> Result<AppointmentsFound, Failure> {
        clinic.search_appointments(&self);
        clinic.keep_the_query_of(request);
        Ok(AppointmentsFound { search: self })
    }

    fn present(appointments_found: AppointmentsFound) -> Answer<AppointmentsFoundView> {
        Answer::ok(AppointmentsFoundView(appointments_found))
    }
}

fn app(clinic: &Clinic) -> Router {
    UrlRoutes::new(ClinicFailurePage)
        .route_get_to::<DoctorAppointmentsUrl>()
        .router()
        .unwrap()
        .with_state(clinic.clone())
}

async fn answer_of_get(app: &Router, url: &str) -> Response {
    let request = Request::get(url).body(Body::empty()).unwrap();
    app.clone().oneshot(request).await.unwrap()
}

async fn body_of(response: Response) -> Bytes {
    to_bytes(response.into_body(), usize::MAX).await.unwrap()
}

#[tokio::test]
async fn get_at_a_url_with_a_query_calls_the_controller_with_the_url_read_from_it() {
    let clinic = Clinic::default();

    let response = answer_of_get(
        &app(&clinic),
        "/doctors/7/appointments?patient=smith&page=2",
    )
    .await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        clinic.appointments_searched_for(),
        [appointments_of_doctor_7(Some("smith"), Some(2))]
    );
}

#[tokio::test]
async fn a_query_written_another_way_than_its_url_prints_it_answers_200_and_no_redirect() {
    for query_written_another_way in [
        "page=2&patient=smith",
        "patient=smith&page=02",
        "patient=smith&page=%32",
        "patient=smith&day=&page=2",
        "patient=smith&page=2&mode=dark",
    ] {
        let clinic = Clinic::default();
        let url = format!("/doctors/7/appointments?{query_written_another_way}");

        let response = answer_of_get(&app(&clinic), &url).await;

        assert_eq!(response.status(), StatusCode::OK, "{url}");
        assert_eq!(response.headers().get(LOCATION), None, "{url}");
        assert_eq!(
            clinic.appointments_searched_for(),
            [appointments_of_doctor_7(Some("smith"), Some(2))],
            "{url}"
        );
    }
}

#[tokio::test]
async fn the_empty_fields_a_form_sends_answer_200_with_the_url_that_leaves_them_out() {
    for url in [
        "/doctors/7/appointments?patient=&page=",
        "/doctors/7/appointments?",
        "/doctors/7/appointments",
    ] {
        let clinic = Clinic::default();

        let response = answer_of_get(&app(&clinic), url).await;

        assert_eq!(response.status(), StatusCode::OK, "{url}");
        assert_eq!(response.headers().get(LOCATION), None, "{url}");
        assert_eq!(
            clinic.appointments_searched_for(),
            [appointments_of_doctor_7(None, None)],
            "{url}"
        );
    }
}

#[tokio::test]
async fn the_controller_receives_the_query_of_the_request_as_it_was_sent() {
    let clinic = Clinic::default();

    let response = answer_of_get(
        &app(&clinic),
        "/doctors/7/appointments?mode=dark&page=02&patient=",
    )
    .await;

    assert_eq!(
        clinic.queries_of_the_requests(),
        [Some("mode=dark&page=02&patient=".to_owned())]
    );
    assert_eq!(
        body_of(response).await,
        "<p>/doctors/7/appointments?page=2</p>"
    );
}

#[tokio::test]
async fn a_query_that_does_not_read_as_a_url_of_its_route_answers_404_and_calls_no_use_case() {
    let clinic = Clinic::default();

    for url in [
        "/doctors/7/appointments?page=two",
        "/doctors/7/appointments?page=2&page=3",
        "/doctors/7/appointments?patient=%FF",
        "/doctors/007/appointments?page=two",
    ] {
        let response = answer_of_get(&app(&clinic), url).await;

        assert_eq!(response.status(), StatusCode::NOT_FOUND, "{url}");
    }
    assert_eq!(clinic.appointments_searched_for(), NO_SEARCH);
}

proptest! {
    #[test]
    fn another_spelling_of_the_path_answers_308_with_any_query_that_reads_as_it_was_sent(
        query in "((patient|page|mode)(=([0-9a-z+=/?:@]|%[0-9A-F]{2}){0,3})?&){0,3}",
    ) {
        let app = app(&Clinic::default());
        let printed_path_and_query = format!("/doctors/7/appointments?{query}");
        let another_spelling = format!("/doctors/007/appointments?{query}");

        let at_the_printed_path = answered(answer_of_get(&app, &printed_path_and_query));
        let at_another_spelling = answered(answer_of_get(&app, &another_spelling));

        if at_the_printed_path.status() == StatusCode::OK {
            prop_assert_eq!(at_another_spelling.status(), StatusCode::PERMANENT_REDIRECT);
            prop_assert_eq!(
                at_another_spelling.headers().get(LOCATION).unwrap(),
                &printed_path_and_query
            );
        } else {
            prop_assert_eq!(at_the_printed_path.status(), StatusCode::NOT_FOUND);
            prop_assert_eq!(at_another_spelling.status(), StatusCode::NOT_FOUND);
        }
    }
}

#[tokio::test]
async fn another_spelling_of_the_path_answers_308_with_the_query_as_it_was_sent() {
    let clinic = Clinic::default();

    let response = answer_of_get(
        &app(&clinic),
        "/doctors/007/appointments?mode=dark&page=02&patient=",
    )
    .await;

    assert_eq!(response.status(), StatusCode::PERMANENT_REDIRECT);
    assert_eq!(
        response.headers().get(LOCATION).unwrap(),
        "/doctors/7/appointments?mode=dark&page=02&patient="
    );
    assert_eq!(clinic.appointments_searched_for(), NO_SEARCH);
}

#[tokio::test]
async fn a_request_reaches_the_controller_however_long_the_url_it_reads_as_prints() {
    let clinic = Clinic::default();
    let patient_that_prints_three_times_what_is_sent = "!".repeat(30_000);

    let response = answer_of_get(
        &app(&clinic),
        &format!("/doctors/7/appointments?patient={patient_that_prints_three_times_what_is_sent}"),
    )
    .await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        clinic.appointments_searched_for(),
        [appointments_of_doctor_7(
            Some(&patient_that_prints_three_times_what_is_sent),
            None
        )]
    );
}

struct AppointmentsOfADayUrl {
    day: String,
}

impl ResourceUrl for AppointmentsOfADayUrl {
    type Parameters = (String,);

    const URL_PATTERN: UrlPattern<Self::Parameters> = UrlPattern::ROOT
        .segment("appointments")
        .query_parameter::<String>("day");

    fn from_parameters((day,): Self::Parameters) -> Self {
        Self { day }
    }

    fn parameters(&self) -> (&String,) {
        (&self.day,)
    }
}

struct AppointmentsOfADay {
    day: String,
}

impl Related for AppointmentsOfADay {}

impl Resource for AppointmentsOfADay {
    type CanonicalUrl = AppointmentsOfADayUrl;

    fn canonical_url(&self) -> AppointmentsOfADayUrl {
        AppointmentsOfADayUrl {
            day: self.day.clone(),
        }
    }
}

struct AppointmentsOfADayView(AppointmentsOfADay);

impl View for AppointmentsOfADayView {
    fn title(&self) -> String {
        "Appointments".to_owned()
    }

    fn draw(&self, _outlet: &Outlet) -> Html {
        Html::trusted(format!("<p>{}</p>", self.0.canonical_url().printed()))
    }
}

impl Get for AppointmentsOfADayUrl {
    type State = ();
    type Resource = AppointmentsOfADay;
    type View = AppointmentsOfADayView;

    async fn get(self, _request: &Parts, (): &()) -> Result<AppointmentsOfADay, Failure> {
        Ok(AppointmentsOfADay { day: self.day })
    }

    fn present(appointments: AppointmentsOfADay) -> Answer<AppointmentsOfADayView> {
        Answer::ok(AppointmentsOfADayView(appointments))
    }
}

fn app_that_answers_the_appointments_of_a_day() -> Router {
    UrlRoutes::new(ClinicFailurePage)
        .route_get_to::<AppointmentsOfADayUrl>()
        .router()
        .unwrap()
}

#[tokio::test]
async fn a_request_without_a_parameter_every_url_of_the_type_writes_answers_404() {
    let app = app_that_answers_the_appointments_of_a_day();

    for url_without_the_day in ["/appointments", "/appointments?page=2"] {
        assert_eq!(
            answer_of_get(&app, url_without_the_day).await.status(),
            StatusCode::NOT_FOUND,
            "{url_without_the_day}"
        );
    }
}

#[tokio::test]
async fn a_request_with_the_parameter_every_url_of_the_type_writes_answers_200() {
    let app = app_that_answers_the_appointments_of_a_day();

    let response = answer_of_get(&app, "/appointments?day=monday").await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_of(response).await, "<p>/appointments?day=monday</p>");
}

struct DoctorAppointmentsOfAPageUrl {
    page: Option<u64>,
    doctor: u64,
}

impl ResourceUrl for DoctorAppointmentsOfAPageUrl {
    type Parameters = (Option<u64>, u64);

    const URL_PATTERN: UrlPattern<Self::Parameters> = UrlPattern::ROOT
        .segment("doctors")
        .query_parameter::<Option<u64>>("page")
        .parameter::<u64>()
        .segment("appointments");

    fn from_parameters((page, doctor): Self::Parameters) -> Self {
        Self { page, doctor }
    }

    fn parameters(&self) -> (&Option<u64>, &u64) {
        (&self.page, &self.doctor)
    }
}

impl Get for DoctorAppointmentsOfAPageUrl {
    type State = Clinic;
    type Resource = AppointmentsFound;
    type View = AppointmentsFoundView;

    async fn get(self, request: &Parts, clinic: &Clinic) -> Result<AppointmentsFound, Failure> {
        DoctorAppointmentsUrl {
            doctor: self.doctor,
            patient: None,
            page: self.page,
        }
        .get(request, clinic)
        .await
    }

    fn present(appointments_found: AppointmentsFound) -> Answer<AppointmentsFoundView> {
        DoctorAppointmentsUrl::present(appointments_found)
    }
}

#[test]
fn two_url_types_at_one_place_are_an_error_wherever_their_query_parameters_are_added() {
    let router = UrlRoutes::new(ClinicFailurePage)
        .route_get_to::<DoctorAppointmentsUrl>()
        .route_get_to::<DoctorAppointmentsOfAPageUrl>()
        .router();

    let error = router.unwrap_err().to_string();

    assert!(
        error
            .contains("`get_with_a_query::DoctorAppointmentsUrl` at `/doctors/{u64}/appointments`"),
        "{error}"
    );
    assert!(
        error.contains(
            "`get_with_a_query::DoctorAppointmentsOfAPageUrl` at `/doctors/{u64}/appointments`"
        ),
        "{error}"
    );
}

#[tokio::test]
async fn a_query_parameter_added_before_the_parameter_of_a_segment_is_read_and_answered() {
    let clinic = Clinic::default();
    let app = UrlRoutes::new(ClinicFailurePage)
        .route_get_to::<DoctorAppointmentsOfAPageUrl>()
        .router()
        .unwrap()
        .with_state(clinic.clone());

    let response = answer_of_get(&app, "/doctors/7/appointments?page=2").await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        clinic.appointments_searched_for(),
        [appointments_of_doctor_7(None, Some(2))]
    );
}
