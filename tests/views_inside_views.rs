mod answered;
mod clinic_failure_page;
mod status_of_each_kind;

use std::sync::{Arc, Mutex};

use answered::answered;
use axum::{
    Router,
    body::{Body, to_bytes},
    extract::{self, OriginalUri},
    http::{
        HeaderValue, Request, StatusCode,
        header::{CACHE_CONTROL, CONTENT_TYPE, ETAG, LOCATION, VARY},
        request::Parts,
    },
    middleware::{self, Next},
    response::{IntoResponse, Redirect, Response},
};
use clinic_failure_page::{ClinicFailurePage, in_the_failure_page};
use htmx_rust::{
    Answer, DrawViewsInsideOneAnother, Failure, Get, Html, MOST_VIEWS_ONE_INSIDE_ANOTHER, Outlet,
    PrintedUrl, Related, Relation, Resource, ResourceUrl, ResourceUrlAsText, UrlPattern, UrlRoutes,
    View,
    actionable_error::{Error, ErrorKind},
};
use proptest::prelude::*;
use status_of_each_kind::{A_MESSAGE_THAT_HTML_READS_AS_TEXT, a_kind_and_its_status};
use tower::ServiceExt;

const WHO_ASKS: &str = "who-asks";
const A_PATIENT: &str = "a patient";

#[derive(Clone)]
struct Clinic {
    visiting_doctors: Vec<u64>,
    doctor_it_fails_to_find: Option<DoctorTheClinicFailsToFind>,
    folders: Vec<Folder>,
    use_cases_asked: Arc<Mutex<Vec<UseCaseAsked>>>,
    requests_received: Arc<Mutex<Vec<RequestReceived>>>,
}

#[derive(Clone)]
struct DoctorTheClinicFailsToFind {
    doctor: u64,
    kind_of_the_error: ErrorKind,
    message_of_the_error: String,
}

/// A request as a controller received it: what it is for, and what axum's `OriginalUri` holds.
#[derive(Debug, Clone, PartialEq)]
struct RequestReceived {
    is_for: String,
    url_requested: Option<String>,
}

fn request_for(is_for: &str, url_requested: &str) -> RequestReceived {
    RequestReceived {
        is_for: is_for.to_owned(),
        url_requested: Some(url_requested.to_owned()),
    }
}

#[derive(Debug, Clone, PartialEq)]
struct UseCaseAsked {
    asked_for: String,
    who_asks: Option<String>,
}

fn asked_for(asked_for: &str) -> UseCaseAsked {
    UseCaseAsked {
        asked_for: asked_for.to_owned(),
        who_asks: None,
    }
}

fn asked_by_a_patient_for(asked_for: &str) -> UseCaseAsked {
    UseCaseAsked {
        who_asks: Some(A_PATIENT.to_owned()),
        ..self::asked_for(asked_for)
    }
}

impl Clinic {
    fn new() -> Self {
        Self {
            visiting_doctors: Vec::new(),
            doctor_it_fails_to_find: None,
            folders: Vec::new(),
            use_cases_asked: Arc::default(),
            requests_received: Arc::default(),
        }
    }

    fn with_folders(folders: impl IntoIterator<Item = Folder>) -> Self {
        Self {
            folders: folders.into_iter().collect(),
            ..Self::new()
        }
    }

    fn where_the_doctor_only_visits(self, doctor: u64) -> Self {
        Self {
            visiting_doctors: vec![doctor],
            ..self
        }
    }

    fn where_the_doctor_left(self, doctor: u64) -> Self {
        self.that_fails_to_find_the_doctor_with(
            doctor,
            ErrorKind::NotFound,
            &message_that_the_doctor_left(doctor),
        )
    }

    fn that_fails_to_find_the_doctor_with(
        self,
        doctor: u64,
        kind_of_the_error: ErrorKind,
        message_of_the_error: &str,
    ) -> Self {
        Self {
            doctor_it_fails_to_find: Some(DoctorTheClinicFailsToFind {
                doctor,
                kind_of_the_error,
                message_of_the_error: message_of_the_error.to_owned(),
            }),
            ..self
        }
    }

    fn find_doctor(&self, doctor: u64) -> Result<Doctor, Error> {
        if let Some(it_fails_to_find) = &self.doctor_it_fails_to_find
            && it_fails_to_find.doctor == doctor
        {
            return Err(Error::new(
                it_fails_to_find.kind_of_the_error,
                &it_fails_to_find.message_of_the_error,
            ));
        }
        Ok(Doctor {
            doctor,
            only_visits_the_clinic: self.visiting_doctors.contains(&doctor),
        })
    }

    fn keep_use_case_asked(&self, asked_for: String, request: &Parts) {
        let who_asks = request
            .headers
            .get(WHO_ASKS)
            .map(|who_asks| who_asks.to_str().unwrap().to_owned());
        self.use_cases_asked.lock().unwrap().push(UseCaseAsked {
            asked_for,
            who_asks,
        });
        self.requests_received
            .lock()
            .unwrap()
            .push(RequestReceived {
                is_for: request.uri.to_string(),
                url_requested: request
                    .extensions
                    .get::<OriginalUri>()
                    .map(|OriginalUri(url_requested)| url_requested.to_string()),
            });
    }

    fn requests_received(&self) -> Vec<RequestReceived> {
        self.requests_received.lock().unwrap().clone()
    }

    fn use_cases_asked(&self) -> Vec<UseCaseAsked> {
        self.use_cases_asked.lock().unwrap().clone()
    }
}

struct HomeUrl;

impl ResourceUrl for HomeUrl {
    type Parameters = ();

    const URL_PATTERN: UrlPattern = UrlPattern::ROOT;

    fn from_parameters((): ()) -> Self {
        Self
    }

    fn parameters(&self) {}
}

impl Get for HomeUrl {
    type State = Clinic;
    type Resource = Home;
    type View = HomeView;

    async fn get(self, request: &Parts, clinic: &Clinic) -> Result<Home, Failure> {
        clinic.keep_use_case_asked("home".to_owned(), request);
        Ok(Home)
    }

    fn present(home: Home) -> Answer<HomeView> {
        Answer::ok(HomeView(home))
    }
}

struct Home;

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
        "Seaside".to_owned()
    }

    fn draw(&self, outlet: &Outlet) -> Html {
        Html::trusted(format!(
            "<html><head><title>{}</title></head><body><main>{}</main></body></html>",
            outlet.title_of_innermost_view(),
            outlet.drawn_inside().map_or("<p>Welcome</p>", Html::as_str)
        ))
    }
}

struct DoctorUrl {
    doctor: u64,
}

impl ResourceUrl for DoctorUrl {
    type Parameters = (u64,);

    const URL_PATTERN: UrlPattern<(u64,)> = UrlPattern::ROOT.segment("doctors").parameter::<u64>();

    fn from_parameters((doctor,): (u64,)) -> Self {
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

    async fn get(self, request: &Parts, clinic: &Clinic) -> Result<Doctor, Failure> {
        clinic.keep_use_case_asked(format!("doctor {}", self.doctor), request);
        Ok(clinic.find_doctor(self.doctor)?)
    }

    fn present(doctor: Doctor) -> Answer<DoctorView> {
        Answer::ok(DoctorView(doctor))
    }
}

struct Doctor {
    doctor: u64,
    only_visits_the_clinic: bool,
}

impl Related for Doctor {
    fn get_related_url(&self, relation: Relation) -> Option<PrintedUrl> {
        match relation {
            Relation::UP if !self.only_visits_the_clinic => Some(HomeUrl.printed()),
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

struct DoctorView(Doctor);

impl View for DoctorView {
    fn title(&self) -> String {
        format!("Doctor {}", self.0.doctor)
    }

    fn draw(&self, outlet: &Outlet) -> Html {
        Html::trusted(format!(
            "<h1>Doctor {}</h1><section>{}</section>",
            self.0.doctor,
            outlet
                .drawn_inside()
                .map_or("<p>No appointment chosen</p>", Html::as_str)
        ))
    }
}

struct DoctorAppointmentUrl {
    doctor: u64,
    appointment: u64,
}

impl ResourceUrl for DoctorAppointmentUrl {
    type Parameters = (u64, u64);

    const URL_PATTERN: UrlPattern<(u64, u64)> = UrlPattern::ROOT
        .segment("doctors")
        .parameter::<u64>()
        .segment("appointments")
        .parameter::<u64>();

    fn from_parameters((doctor, appointment): (u64, u64)) -> Self {
        Self {
            doctor,
            appointment,
        }
    }

    fn parameters(&self) -> (&u64, &u64) {
        (&self.doctor, &self.appointment)
    }
}

impl Get for DoctorAppointmentUrl {
    type State = Clinic;
    type Resource = DoctorAppointment;
    type View = DoctorAppointmentView;

    async fn get(self, request: &Parts, clinic: &Clinic) -> Result<DoctorAppointment, Failure> {
        clinic.keep_use_case_asked(
            format!("appointment {} of doctor {}", self.appointment, self.doctor),
            request,
        );
        Ok(DoctorAppointment {
            doctor: self.doctor,
            appointment: self.appointment,
        })
    }

    fn present(appointment: DoctorAppointment) -> Answer<DoctorAppointmentView> {
        Answer::ok(DoctorAppointmentView(appointment))
    }
}

struct DoctorAppointment {
    doctor: u64,
    appointment: u64,
}

impl Related for DoctorAppointment {
    fn get_related_url(&self, relation: Relation) -> Option<PrintedUrl> {
        match relation {
            Relation::UP => Some(
                DoctorUrl {
                    doctor: self.doctor,
                }
                .printed(),
            ),
            _ => None,
        }
    }
}

impl Resource for DoctorAppointment {
    type CanonicalUrl = DoctorAppointmentUrl;

    fn canonical_url(&self) -> DoctorAppointmentUrl {
        DoctorAppointmentUrl {
            doctor: self.doctor,
            appointment: self.appointment,
        }
    }
}

struct DoctorAppointmentView(DoctorAppointment);

impl View for DoctorAppointmentView {
    fn title(&self) -> String {
        format!("Appointment {}", self.0.appointment)
    }

    fn draw(&self, _outlet: &Outlet) -> Html {
        Html::trusted(format!("<p>Appointment {}</p>", self.0.appointment))
    }
}

struct FolderUrl {
    name: String,
    shelf: Option<String>,
}

fn folder_url(name: &str) -> PrintedUrl {
    FolderUrl {
        name: name.to_owned(),
        shelf: None,
    }
    .printed()
}

fn folder_asked_for(name: &str, shelf: Option<&str>) -> String {
    match shelf {
        Some(shelf) => format!("folder {name} on shelf {shelf}"),
        None => format!("folder {name}"),
    }
}

impl ResourceUrl for FolderUrl {
    type Parameters = (String, Option<String>);

    const URL_PATTERN: UrlPattern<Self::Parameters> = UrlPattern::ROOT
        .segment("folders")
        .parameter::<String>()
        .query_parameter::<Option<String>>("shelf");

    fn from_parameters((name, shelf): Self::Parameters) -> Self {
        Self { name, shelf }
    }

    fn parameters(&self) -> (&String, &Option<String>) {
        (&self.name, &self.shelf)
    }
}

impl Get for FolderUrl {
    type State = Clinic;
    type Resource = Folder;
    type View = FolderView;

    async fn get(self, request: &Parts, clinic: &Clinic) -> Result<Folder, Failure> {
        clinic.keep_use_case_asked(folder_asked_for(&self.name, self.shelf.as_deref()), request);
        Ok(clinic
            .folders
            .iter()
            .find(|folder| folder.name == self.name)
            .cloned()
            .unwrap_or(Folder {
                name: self.name,
                is_in: None,
                is_closed: false,
            }))
    }

    fn present(folder: Folder) -> Answer<FolderView> {
        Answer::ok(FolderView(folder))
    }
}

#[derive(Clone)]
struct Folder {
    name: String,
    is_in: Option<PrintedUrl>,
    is_closed: bool,
}

fn closed_folder(name: &str) -> Folder {
    Folder {
        name: name.to_owned(),
        is_in: None,
        is_closed: true,
    }
}

fn folder_in(name: &str, is_in: PrintedUrl) -> Folder {
    Folder {
        name: name.to_owned(),
        is_in: Some(is_in),
        is_closed: false,
    }
}

fn folders_numbered_from_1_each_in_the_one_before(folders: usize) -> Vec<Folder> {
    let folder_1_in_no_folder = Folder {
        name: 1.to_string(),
        is_in: None,
        is_closed: false,
    };
    let each_other_folder_in_the_one_before = (2..=folders)
        .map(|number| folder_in(&number.to_string(), folder_url(&(number - 1).to_string())));
    std::iter::once(folder_1_in_no_folder)
        .chain(each_other_folder_in_the_one_before)
        .collect()
}

fn url_of_a_view_that_draws_nothing_of_what_is_inside_it() -> PrintedUrl {
    DoctorAppointmentUrl {
        doctor: 7,
        appointment: 3,
    }
    .printed()
}

impl Related for Folder {
    fn get_related_url(&self, relation: Relation) -> Option<PrintedUrl> {
        match relation {
            Relation::UP => self.is_in.clone(),
            _ => None,
        }
    }
}

impl Resource for Folder {
    type CanonicalUrl = FolderUrl;

    fn canonical_url(&self) -> FolderUrl {
        FolderUrl {
            name: self.name.clone(),
            shelf: None,
        }
    }
}

struct FolderView(Folder);

impl View for FolderView {
    fn title(&self) -> String {
        format!("Folder {}", self.0.name)
    }

    fn draw(&self, outlet: &Outlet) -> Html {
        let folder = &self.0;
        let drawn_inside = outlet.drawn_inside();
        Html::trusted(if folder.is_closed {
            let empty_or_full = if drawn_inside.is_some() {
                "full"
            } else {
                "empty"
            };
            format!("<div>Closed folder {}, {empty_or_full}</div>", folder.name)
        } else {
            format!(
                "<div>Folder {}{}</div>",
                folder.name,
                drawn_inside.map_or("", Html::as_str)
            )
        })
    }
}

struct UrlTheAppRoutesNothingTo;

impl ResourceUrl for UrlTheAppRoutesNothingTo {
    type Parameters = ();

    const URL_PATTERN: UrlPattern = UrlPattern::ROOT.segment("archive");

    fn from_parameters((): ()) -> Self {
        Self
    }

    fn parameters(&self) {}
}

fn routes_of_every_url_type() -> UrlRoutes<Clinic, ClinicFailurePage> {
    UrlRoutes::new(ClinicFailurePage)
        .route_get_to::<HomeUrl>()
        .route_get_to::<DoctorUrl>()
        .route_get_to::<DoctorAppointmentUrl>()
        .route_get_to::<FolderUrl>()
}

fn app_of(clinic: &Clinic) -> Router {
    routes_of_every_url_type()
        .router()
        .unwrap()
        .with_state(clinic.clone())
        .drawing_views_inside_one_another()
}

async fn status_and_html_answered_to(app: &Router, request: Request<Body>) -> (StatusCode, String) {
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (status, String::from_utf8(body.to_vec()).unwrap())
}

async fn status_and_html_answered_to_get(app: &Router, path: &str) -> (StatusCode, String) {
    status_and_html_answered_to(app, Request::get(path).body(Body::empty()).unwrap()).await
}

async fn html_answered_to_get(app: &Router, path: &str) -> String {
    let (status, html) = status_and_html_answered_to_get(app, path).await;
    assert_eq!(status, StatusCode::OK);
    html
}

const ANSWER_500_WITH_NOTHING_DRAWN: (StatusCode, &str) = (StatusCode::INTERNAL_SERVER_ERROR, "");

async fn assert_get_answers_500_with_nothing_drawn(app: &Router, path: &str) {
    let (status, html) = status_and_html_answered_to_get(app, path).await;
    assert_eq!((status, html.as_str()), ANSWER_500_WITH_NOTHING_DRAWN);
}

const APPOINTMENT_3_INSIDE_DOCTOR_7_INSIDE_THE_HOME: &str = "<html><head><title>Appointment 3</title></head><body><main>\
     <h1>Doctor 7</h1><section><p>Appointment 3</p></section>\
     </main></body></html>";

#[test]
fn an_outlet_gives_what_is_drawn_inside_it_each_time_it_is_asked() {
    let appointment_drawn = Html::trusted("<p>Appointment 3</p>");
    let outlet = Outlet::with(appointment_drawn.clone(), "Appointment 3");

    assert_eq!(outlet.drawn_inside(), Some(&appointment_drawn));
    assert_eq!(outlet.drawn_inside(), Some(&appointment_drawn));
    assert_eq!(outlet.title_of_innermost_view(), "Appointment 3");
}

#[test]
fn an_outlet_with_nothing_inside_gives_nothing_and_the_title_of_its_view() {
    let outlet = Outlet::with_nothing_inside("Doctor 7");

    assert_eq!(outlet.drawn_inside(), None);
    assert_eq!(outlet.title_of_innermost_view(), "Doctor 7");
}

#[tokio::test]
async fn a_view_is_drawn_in_the_outlet_of_the_view_at_its_up_and_that_one_at_its_own_up() {
    let app = app_of(&Clinic::new());

    let html = html_answered_to_get(&app, "/doctors/7/appointments/3").await;

    assert_eq!(html, APPOINTMENT_3_INSIDE_DOCTOR_7_INSIDE_THE_HOME);
}

#[tokio::test]
async fn the_view_requested_draws_the_default_content_of_its_outlet_and_gives_the_title() {
    let app = app_of(&Clinic::new());

    let html = html_answered_to_get(&app, "/doctors/7").await;

    assert_eq!(
        html,
        "<html><head><title>Doctor 7</title></head><body><main>\
         <h1>Doctor 7</h1><section><p>No appointment chosen</p></section>\
         </main></body></html>"
    );
}

#[tokio::test]
async fn what_never_gives_an_up_is_answered_with_what_its_view_draws_and_its_own_title() {
    let app = app_of(&Clinic::new());

    let html = html_answered_to_get(&app, "/").await;

    assert_eq!(
        html,
        "<html><head><title>Seaside</title></head><body><main><p>Welcome</p></main></body></html>"
    );
}

#[tokio::test]
async fn what_gives_no_up_for_its_state_is_answered_with_what_its_view_draws() {
    let clinic = Clinic::new().where_the_doctor_only_visits(9);
    let app = app_of(&clinic);

    let html = html_answered_to_get(&app, "/doctors/9").await;

    assert_eq!(
        html,
        "<h1>Doctor 9</h1><section><p>No appointment chosen</p></section>"
    );
    assert_eq!(clinic.use_cases_asked(), [asked_for("doctor 9")]);
}

#[tokio::test]
async fn a_view_on_the_way_up_whose_resource_gives_no_up_is_the_outermost_one_drawn() {
    let clinic = Clinic::new().where_the_doctor_only_visits(9);
    let app = app_of(&clinic);

    let html = html_answered_to_get(&app, "/doctors/9/appointments/5").await;

    assert_eq!(
        html,
        "<h1>Doctor 9</h1><section><p>Appointment 5</p></section>"
    );
    assert_eq!(
        clinic.use_cases_asked(),
        [
            asked_for("appointment 5 of doctor 9"),
            asked_for("doctor 9")
        ]
    );
}

#[tokio::test]
async fn each_controller_on_the_way_up_receives_a_request_for_its_own_url_with_the_headers_sent() {
    let clinic = Clinic::new();
    let app = app_of(&clinic);

    let request_of_a_patient = Request::get("/doctors/7/appointments/3")
        .header(WHO_ASKS, A_PATIENT)
        .body(Body::empty())
        .unwrap();
    status_and_html_answered_to(&app, request_of_a_patient).await;

    assert_eq!(
        clinic.use_cases_asked(),
        [
            asked_by_a_patient_for("appointment 3 of doctor 7"),
            asked_by_a_patient_for("doctor 7"),
            asked_by_a_patient_for("home"),
        ]
    );
    assert_eq!(
        clinic.requests_received(),
        [
            request_for("/doctors/7/appointments/3", "/doctors/7/appointments/3"),
            request_for("/doctors/7", "/doctors/7/appointments/3"),
            request_for("/", "/doctors/7/appointments/3"),
        ]
    );
}

async fn ask_who_does_not_say_who_asks_to_sign_in(
    OriginalUri(url_requested): OriginalUri,
    request: extract::Request,
    route: Next,
) -> Response {
    if request.headers().contains_key(WHO_ASKS) {
        route.run(request).await
    } else {
        Redirect::to(&format!("/sign-in?return-to={url_requested}")).into_response()
    }
}

fn app_where_a_doctor_is_shown_only_to_who_says_who_asks(clinic: &Clinic) -> Router {
    let routes_open_to_all = UrlRoutes::new(ClinicFailurePage)
        .route_get_to::<HomeUrl>()
        .route_get_to::<DoctorAppointmentUrl>()
        .router()
        .unwrap();
    let routes_of_who_says_who_asks = UrlRoutes::new(ClinicFailurePage)
        .route_get_to::<DoctorUrl>()
        .router()
        .unwrap()
        .layer(middleware::from_fn(
            ask_who_does_not_say_who_asks_to_sign_in,
        ));
    routes_open_to_all
        .merge(routes_of_who_says_who_asks)
        .with_state(clinic.clone())
        .drawing_views_inside_one_another()
}

#[tokio::test]
async fn a_layer_over_the_route_of_an_up_runs_and_what_it_answers_is_what_the_client_receives() {
    let clinic = Clinic::new();
    let app = app_where_a_doctor_is_shown_only_to_who_says_who_asks(&clinic);

    let request_that_does_not_say_who_asks = Request::get("/doctors/7/appointments/3")
        .body(Body::empty())
        .unwrap();
    let answer = app
        .clone()
        .oneshot(request_that_does_not_say_who_asks)
        .await
        .unwrap();

    assert_eq!(answer.status(), StatusCode::SEE_OTHER);
    assert_eq!(
        answer.headers().get(LOCATION).unwrap(),
        "/sign-in?return-to=/doctors/7/appointments/3"
    );
    assert_eq!(
        clinic.use_cases_asked(),
        [asked_for("appointment 3 of doctor 7")]
    );
}

#[tokio::test]
async fn an_up_across_two_url_routes_is_drawn_and_a_layer_over_its_route_lets_it_through() {
    let app = app_where_a_doctor_is_shown_only_to_who_says_who_asks(&Clinic::new());

    let request_of_a_patient = Request::get("/doctors/7/appointments/3")
        .header(WHO_ASKS, A_PATIENT)
        .body(Body::empty())
        .unwrap();
    let (status, html) = status_and_html_answered_to(&app, request_of_a_patient).await;

    assert_eq!(
        (status, html.as_str()),
        (
            StatusCode::OK,
            APPOINTMENT_3_INSIDE_DOCTOR_7_INSIDE_THE_HOME
        )
    );
}

const ANSWERED_AT: &str = "answered-at";

async fn say_where_it_answered_and_keep_only_an_appointment_out_of_caches(
    request: extract::Request,
    route: Next,
) -> Response {
    let path = request.uri().path().to_owned();
    let mut answer = route.run(request).await;
    let (cache_control, varies_by) = if path.contains("appointments") {
        ("no-store", "cookie")
    } else {
        ("public", "accept-encoding")
    };
    let headers = answer.headers_mut();
    headers.insert(CACHE_CONTROL, HeaderValue::from_static(cache_control));
    headers.insert(VARY, HeaderValue::from_static(varies_by));
    if let Ok(answered_at) = HeaderValue::from_str(&path) {
        headers.insert(ETAG, answered_at.clone());
        headers.insert(ANSWERED_AT, answered_at);
    }
    answer
}

fn app_whose_layer_says_where_it_answered_and_keeps_only_an_appointment_out_of_caches(
    clinic: Clinic,
) -> Router {
    routes_of_every_url_type()
        .router()
        .unwrap()
        .layer(middleware::from_fn(
            say_where_it_answered_and_keep_only_an_appointment_out_of_caches,
        ))
        .with_state(clinic)
        .drawing_views_inside_one_another()
}

fn values_of_header(answer: &Response, name: &str) -> Vec<String> {
    answer
        .headers()
        .get_all(name)
        .iter()
        .map(|value| value.to_str().unwrap().to_owned())
        .collect()
}

#[tokio::test]
async fn the_client_receives_the_document_with_the_headers_answered_to_the_url_it_requested_but_for_those_of_the_body()
 {
    let app = app_whose_layer_says_where_it_answered_and_keeps_only_an_appointment_out_of_caches(
        Clinic::new(),
    );

    let request = Request::get("/doctors/7/appointments/3")
        .body(Body::empty())
        .unwrap();
    let answer = app.oneshot(request).await.unwrap();

    assert_eq!(
        values_of_header(&answer, CACHE_CONTROL.as_str()),
        ["no-store"]
    );
    assert_eq!(
        values_of_header(&answer, ANSWERED_AT),
        ["/doctors/7/appointments/3"]
    );
    assert_eq!(
        values_of_header(&answer, CONTENT_TYPE.as_str()),
        ["text/html; charset=utf-8"]
    );
    assert_eq!(values_of_header(&answer, ETAG.as_str()), ["/"]);
    assert_eq!(
        values_of_header(&answer, VARY.as_str()),
        ["cookie", "accept-encoding"]
    );
    let body = to_bytes(answer.into_body(), usize::MAX).await.unwrap();
    assert_eq!(body, APPOINTMENT_3_INSIDE_DOCTOR_7_INSIDE_THE_HOME);
}

async fn lead_away_from_the_home_once_its_route_answered(
    request: extract::Request,
    route: Next,
) -> Response {
    let is_for_the_home = request.uri().path() == "/";
    let mut answer = route.run(request).await;
    if is_for_the_home {
        *answer.status_mut() = StatusCode::SEE_OTHER;
        answer
            .headers_mut()
            .insert(LOCATION, HeaderValue::from_static("/sign-in"));
    }
    answer
}

#[tokio::test]
async fn an_answer_a_layer_made_other_than_200_at_the_outermost_up_is_what_the_client_receives() {
    let app = routes_of_every_url_type()
        .router()
        .unwrap()
        .layer(middleware::from_fn(
            lead_away_from_the_home_once_its_route_answered,
        ))
        .with_state(Clinic::new())
        .drawing_views_inside_one_another();

    let request = Request::get("/doctors/7").body(Body::empty()).unwrap();
    let answer = app.oneshot(request).await.unwrap();

    assert_eq!(answer.status(), StatusCode::SEE_OTHER);
    assert_eq!(answer.headers().get(LOCATION).unwrap(), "/sign-in");
}

async fn refuse_an_appointment_once_its_route_answered(
    request: extract::Request,
    route: Next,
) -> Response {
    let is_for_an_appointment = request.uri().path().contains("appointments");
    let mut answer = route.run(request).await;
    if is_for_an_appointment {
        *answer.status_mut() = StatusCode::FORBIDDEN;
    }
    answer
}

#[tokio::test]
async fn an_answer_a_layer_made_other_than_200_is_what_the_client_receives_with_no_up_asked() {
    let clinic = Clinic::new();
    let app = routes_of_every_url_type()
        .router()
        .unwrap()
        .layer(middleware::from_fn(
            refuse_an_appointment_once_its_route_answered,
        ))
        .with_state(clinic.clone())
        .drawing_views_inside_one_another();

    let answer = status_and_html_answered_to_get(&app, "/doctors/7/appointments/3").await;

    assert_eq!(answer, (StatusCode::FORBIDDEN, String::new()));
    assert_eq!(
        clinic.use_cases_asked(),
        [asked_for("appointment 3 of doctor 7")]
    );
}

#[tokio::test]
async fn an_app_that_does_not_draw_views_inside_one_another_answers_500_to_what_gives_an_up() {
    let app = routes_of_every_url_type()
        .router()
        .unwrap()
        .with_state(Clinic::new());

    assert_get_answers_500_with_nothing_drawn(&app, "/doctors/7").await;
    assert_eq!(
        html_answered_to_get(&app, "/").await,
        "<html><head><title>Seaside</title></head><body><main><p>Welcome</p></main></body></html>"
    );
}

#[tokio::test]
async fn a_view_is_drawn_inside_views_of_its_own_url_type() {
    let app = app_of(&Clinic::with_folders(
        folders_numbered_from_1_each_in_the_one_before(3),
    ));

    let html = html_answered_to_get(&app, "/folders/3").await;

    assert_eq!(
        html,
        "<div>Folder 1<div>Folder 2<div>Folder 3</div></div></div>"
    );
}

#[tokio::test]
async fn a_folder_inside_itself_answers_500_once_the_most_views_are_drawn() {
    let clinic = Clinic::with_folders([folder_in("loop", folder_url("loop"))]);
    let app = app_of(&clinic);

    assert_get_answers_500_with_nothing_drawn(&app, "/folders/loop").await;

    assert_eq!(
        clinic.use_cases_asked(),
        vec![asked_for("folder loop"); MOST_VIEWS_ONE_INSIDE_ANOTHER]
    );
}

#[tokio::test]
async fn an_up_the_app_routes_nothing_to_answers_what_the_app_answers_there() {
    let app = app_of(&Clinic::with_folders([folder_in(
        "old",
        UrlTheAppRoutesNothingTo.printed(),
    )]));

    assert_eq!(
        status_and_html_answered_to_get(&app, "/folders/old").await,
        status_and_html_answered_to_get(&app, "/archive").await
    );
    assert_eq!(
        status_and_html_answered_to_get(&app, "/archive").await.0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn an_up_that_prints_more_than_http_holds_in_a_uri_answers_500() {
    let app = app_of(&Clinic::with_folders([folder_in(
        "lost",
        folder_url(&"a".repeat(70_000)),
    )]));

    assert_get_answers_500_with_nothing_drawn(&app, "/folders/lost").await;
}

#[tokio::test]
async fn a_view_on_the_way_up_that_does_not_draw_what_is_inside_it_answers_500() {
    let clinic = Clinic::with_folders([folder_in(
        "notes",
        url_of_a_view_that_draws_nothing_of_what_is_inside_it(),
    )]);
    let app = app_of(&clinic);

    assert_get_answers_500_with_nothing_drawn(&app, "/folders/notes").await;
}

#[tokio::test]
async fn a_view_on_the_way_up_that_asks_what_is_inside_it_and_does_not_draw_it_answers_500() {
    let clinic =
        Clinic::with_folders([folder_in("notes", folder_url("box")), closed_folder("box")]);
    let app = app_of(&clinic);

    assert_eq!(
        html_answered_to_get(&app, "/folders/box").await,
        "<div>Closed folder box, empty</div>"
    );
    assert_get_answers_500_with_nothing_drawn(&app, "/folders/notes").await;
}

fn message_that_the_doctor_left(doctor: u64) -> String {
    format!("doctor {doctor} left the clinic")
}

fn that_the_doctor_left_in_the_failure_page(doctor: u64) -> String {
    in_the_failure_page(
        "Not Found",
        &format!("<p>{}</p>", message_that_the_doctor_left(doctor)),
    )
}

#[tokio::test]
async fn a_use_case_that_fails_at_the_url_requested_is_answered_in_the_failure_page_alone() {
    let clinic = Clinic::new().where_the_doctor_left(9);
    let app = app_of(&clinic);

    let (status, html) = status_and_html_answered_to_get(&app, "/doctors/9").await;

    assert_eq!(
        (status, html),
        (
            StatusCode::NOT_FOUND,
            that_the_doctor_left_in_the_failure_page(9)
        )
    );
    assert_eq!(clinic.use_cases_asked(), [asked_for("doctor 9")]);
}

#[tokio::test]
async fn a_use_case_that_fails_at_an_up_answers_its_status_and_its_failure_alone_and_no_use_case_above_is_asked()
 {
    let clinic = Clinic::new().where_the_doctor_left(9);
    let app = app_of(&clinic);

    let (status, html) = status_and_html_answered_to_get(&app, "/doctors/9/appointments/5").await;

    assert_eq!(
        (status, html),
        (
            StatusCode::NOT_FOUND,
            that_the_doctor_left_in_the_failure_page(9)
        )
    );
    assert_eq!(
        clinic.use_cases_asked(),
        [
            asked_for("appointment 5 of doctor 9"),
            asked_for("doctor 9")
        ]
    );
}

#[tokio::test]
async fn a_failure_at_an_up_is_sent_whole_with_its_own_headers_and_none_answered_before_it() {
    let app = app_whose_layer_says_where_it_answered_and_keeps_only_an_appointment_out_of_caches(
        Clinic::new().where_the_doctor_left(9),
    );

    let request = Request::get("/doctors/9/appointments/5")
        .body(Body::empty())
        .unwrap();
    let answer = app.oneshot(request).await.unwrap();

    assert_eq!(answer.status(), StatusCode::NOT_FOUND);
    assert_eq!(
        values_of_header(&answer, CACHE_CONTROL.as_str()),
        ["public"]
    );
    assert_eq!(values_of_header(&answer, ANSWERED_AT), ["/doctors/9"]);
    assert_eq!(
        values_of_header(&answer, CONTENT_TYPE.as_str()),
        ["text/html; charset=utf-8"]
    );
    assert_eq!(values_of_header(&answer, ETAG.as_str()), ["/doctors/9"]);
    assert_eq!(
        values_of_header(&answer, VARY.as_str()),
        ["accept-encoding"]
    );
}

#[tokio::test]
async fn a_use_case_that_fails_is_answered_in_the_failure_page_by_an_app_that_does_not_draw_views_inside_one_another()
 {
    let app = routes_of_every_url_type()
        .router()
        .unwrap()
        .with_state(Clinic::new().where_the_doctor_left(9));

    let (status, html) = status_and_html_answered_to_get(&app, "/doctors/9").await;

    assert_eq!(
        (status, html),
        (
            StatusCode::NOT_FOUND,
            that_the_doctor_left_in_the_failure_page(9)
        )
    );
}

proptest! {
    #[test]
    fn an_appointment_is_drawn_inside_its_doctor_inside_the_home_whatever_their_numbers(
        appointment: u64,
        doctor: u64,
    ) {
        let app = app_of(&Clinic::new());

        let html = answered(html_answered_to_get(
            &app,
            &format!("/doctors/{doctor}/appointments/{appointment}"),
        ));

        prop_assert_eq!(
            html,
            format!(
                "<html><head><title>Appointment {appointment}</title></head><body><main>\
                 <h1>Doctor {doctor}</h1><section><p>Appointment {appointment}</p></section>\
                 </main></body></html>"
            )
        );
    }

    #[test]
    fn a_use_case_that_fails_at_an_up_answers_the_status_of_its_kind_with_what_its_error_displays_alone_and_asks_nothing_above(
        (kind, status_of_the_kind) in a_kind_and_its_status(),
        message in A_MESSAGE_THAT_HTML_READS_AS_TEXT,
    ) {
        let clinic = Clinic::new().that_fails_to_find_the_doctor_with(9, kind, &message);
        let app = app_of(&clinic);
        let displayed = Error::new(kind, message).to_string();

        let (status, html) = answered(status_and_html_answered_to_get(&app, "/doctors/9/appointments/5"));

        prop_assert_eq!(status, status_of_the_kind);
        prop_assert_eq!(
            html,
            in_the_failure_page(&kind.to_string(), &format!("<p>{displayed}</p>"))
        );
        prop_assert_eq!(
            clinic.use_cases_asked(),
            [asked_for("appointment 5 of doctor 9"), asked_for("doctor 9")]
        );
    }

    #[test]
    fn folders_one_inside_another_are_all_drawn_when_they_are_no_more_than_the_most_views(
        folders in 1..=MOST_VIEWS_ONE_INSIDE_ANOTHER,
    ) {
        let app = app_of(&Clinic::with_folders(folders_numbered_from_1_each_in_the_one_before(folders)));

        let html = answered(html_answered_to_get(&app, &format!("/folders/{folders}")));

        let folders_drawn_from_the_outermost = (1..=folders)
            .map(|number| format!("<div>Folder {number}"))
            .chain((1..=folders).map(|_| "</div>".to_owned()))
            .collect::<String>();
        prop_assert_eq!(html, folders_drawn_from_the_outermost);
    }

    #[test]
    fn more_folders_one_inside_another_than_the_most_views_answer_500(
        folders in MOST_VIEWS_ONE_INSIDE_ANOTHER + 1..=2 * MOST_VIEWS_ONE_INSIDE_ANOTHER,
    ) {
        let app = app_of(&Clinic::with_folders(folders_numbered_from_1_each_in_the_one_before(folders)));

        let (status, html) = answered(status_and_html_answered_to_get(&app, &format!("/folders/{folders}")));

        prop_assert_eq!((status, html.as_str()), ANSWER_500_WITH_NOTHING_DRAWN);
    }

    #[test]
    fn the_controller_at_an_up_receives_the_url_given_with_its_query_and_nothing_of_the_query_sent(
        name_of_the_folder_around in "outer [a-z0-9 ?&=%+#/.]{0,12}",
        its_shelf in proptest::option::of("[a-z0-9 ?&=%+#/.]{1,12}"),
    ) {
        let url_of_the_folder_around = FolderUrl {
            name: name_of_the_folder_around.clone(),
            shelf: its_shelf.clone(),
        };
        let clinic = Clinic::with_folders([folder_in("inner", url_of_the_folder_around.printed())]);
        let app = app_of(&clinic);

        answered(html_answered_to_get(&app, "/folders/inner?shelf=sent"));

        prop_assert_eq!(
            clinic.use_cases_asked(),
            [
                asked_for("folder inner on shelf sent"),
                asked_for(&folder_asked_for(&name_of_the_folder_around, its_shelf.as_deref())),
            ]
        );
    }
}
