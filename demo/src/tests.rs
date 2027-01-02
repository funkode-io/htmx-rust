use std::ops::RangeInclusive;

use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use htmx_rust::{Get, Resource, ResourceUrlAsText, UrlParameter};
use proptest::{collection::vec, option, prelude::*, sample::select};
use tokio::runtime::Runtime;
use tower::ServiceExt;

use crate::{
    clinic::{Clinic, DOCTORS_ON_A_PAGE},
    doctor::Doctor,
    doctors::{DoctorsSearch, DoctorsUrl},
    page_number::PageNumber,
    router_of,
    specialty::Specialty::{self, Cardiology, Dermatology},
};

const NO_DOCTOR: [Specialty; 0] = [];
const SEASIDE_CLINIC: &str = "Seaside Clinic";

fn clinic_whose_doctors_numbered_from_1_are_of(specialties: &[Specialty]) -> Clinic {
    let doctors: Vec<Doctor> = (1..)
        .zip(specialties)
        .map(|(doctor, specialty)| {
            Doctor::new(doctor, format!("Doctor {doctor}").leak(), *specialty)
        })
        .collect();
    Clinic::with_doctors(SEASIDE_CLINIC, doctors.leak())
}

fn clinic_with_cardiologists(count: usize) -> Clinic {
    clinic_whose_doctors_numbered_from_1_are_of(&vec![Cardiology; count])
}

#[derive(Debug, Clone, PartialEq)]
struct Link {
    relation: Option<String>,
    url: String,
    text: String,
}

fn link(url: &str, text: &str) -> Link {
    Link {
        relation: None,
        url: url.to_owned(),
        text: text.to_owned(),
    }
}

fn link_with_relation(relation: &str, url: &str, text: &str) -> Link {
    Link {
        relation: Some(relation.to_owned()),
        ..link(url, text)
    }
}

fn link_to_doctor(doctor: usize) -> Link {
    link(&format!("/doctors/{doctor}"), &format!("Doctor {doctor}"))
}

fn links_to_doctors(doctors: RangeInclusive<usize>) -> Vec<Link> {
    doctors.map(link_to_doctor).collect()
}

fn links_drawn_in(html: &str) -> Vec<Link> {
    html.split("<a ")
        .skip(1)
        .map(|from_its_attributes| {
            let (attributes, from_its_text) = from_its_attributes.split_once('>').unwrap();
            Link {
                relation: attribute(attributes, "rel"),
                url: attribute(attributes, "href").unwrap(),
                text: from_its_text.split_once("</a>").unwrap().0.to_owned(),
            }
        })
        .collect()
}

fn attribute(attributes: &str, name: &str) -> Option<String> {
    let (_, from_its_value) = attributes.split_once(&format!("{name}=\""))?;
    let (value, _) = from_its_value.split_once('"')?;
    Some(value.replace("&amp;", "&"))
}

async fn canonical_url_of_what_the_search_at_finds(clinic: &Clinic, url: &str) -> String {
    let (request, ()) = Request::get(url).body(()).unwrap().into_parts();
    let url_of_the_search =
        DoctorsUrl::from_path_and_query(request.uri.path(), request.uri.query()).unwrap();
    let found = url_of_the_search.get(&request, clinic).await.unwrap();
    found.canonical_url().printed().to_string()
}

fn text_drawn_in<'html>(html: &'html str, element: &str) -> Option<&'html str> {
    let (_, from_its_text) = html.split_once(&format!("<{element}>"))?;
    let (text, _) = from_its_text.split_once(&format!("</{element}>"))?;
    Some(text)
}

fn drawn_without(html: &str, element: &str) -> String {
    let (before_it, from_it) = html.split_once(&format!("<{element}>")).unwrap();
    let (_, after_it) = from_it.split_once(&format!("</{element}>")).unwrap();
    format!("{before_it}{after_it}")
}

async fn answer_of_get(clinic: &Clinic, url: &str) -> (StatusCode, String) {
    let request = Request::get(url).body(Body::empty()).unwrap();
    let response = router_of(clinic.clone())
        .unwrap()
        .oneshot(request)
        .await
        .unwrap();
    let status = response.status();
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (status, String::from_utf8(body.to_vec()).unwrap())
}

async fn html_drawn_at(clinic: &Clinic, url: &str) -> String {
    let (status, html) = answer_of_get(clinic, url).await;
    assert_eq!(status, StatusCode::OK, "GET {url}");
    html
}

fn drawn_in_the_outlet_of_the_home(html: &str) -> &str {
    text_drawn_in(html, "main").unwrap()
}

fn drawn_around_the_outlet_of_the_home_but_for_the_title(html: &str) -> String {
    drawn_without(&drawn_without(html, "main"), "title")
}

fn drawn_by_the_layout_alone(html: &str) -> String {
    drawn_without(
        &drawn_around_the_outlet_of_the_home_but_for_the_title(html),
        "header",
    )
}

async fn links_drawn_in_the_outlet_of_the_home_at(clinic: &Clinic, url: &str) -> Vec<Link> {
    links_drawn_in(drawn_in_the_outlet_of_the_home(
        &html_drawn_at(clinic, url).await,
    ))
}

fn links_of_the_home_to_itself_and_to_each_search() -> Vec<Link> {
    vec![
        link("/", SEASIDE_CLINIC),
        link("/doctors", "All doctors"),
        link("/doctors?specialty=cardiology", "Cardiology"),
        link("/doctors?specialty=dermatology", "Dermatology"),
        link("/doctors?specialty=paediatrics", "Paediatrics"),
    ]
}

fn times_drawn(html: &str, text: &str) -> usize {
    html.matches(text).count()
}

fn url_of_the_relation(links: &[Link], relation: &str) -> Option<String> {
    links
        .iter()
        .find(|link| link.relation.as_deref() == Some(relation))
        .map(|link| link.url.clone())
}

fn links_to_a_doctor(links: Vec<Link>) -> Vec<Link> {
    links
        .into_iter()
        .filter(|link| link.url.starts_with("/doctors/"))
        .collect()
}

#[tokio::test]
async fn the_home_links_to_itself_and_to_the_search_of_all_doctors_and_of_each_specialty() {
    let clinic = clinic_whose_doctors_numbered_from_1_are_of(&NO_DOCTOR);

    assert_eq!(
        links_drawn_in(&html_drawn_at(&clinic, "/").await),
        links_of_the_home_to_itself_and_to_each_search()
    );
}

#[tokio::test]
async fn the_home_draws_its_own_content_in_its_outlet_and_its_own_title() {
    let clinic = clinic_whose_doctors_numbered_from_1_are_of(&NO_DOCTOR);
    let html = html_drawn_at(&clinic, "/").await;

    assert_eq!(
        drawn_in_the_outlet_of_the_home(&html),
        format!("<h1>{SEASIDE_CLINIC}</h1><p>The links above search its doctors.</p>")
    );
    assert_eq!(text_drawn_in(&html, "title"), Some(SEASIDE_CLINIC));
}

#[tokio::test]
async fn a_search_drawn_inside_the_home_is_one_document_with_the_title_of_the_search() {
    let clinic = clinic_with_cardiologists(1);
    let html = html_drawn_at(&clinic, "/doctors").await;

    for drawn_once in ["<html", "<head>", "<title>", "<body>", "<h1>"] {
        assert_eq!(times_drawn(&html, drawn_once), 1, "{drawn_once}");
    }
    assert_eq!(text_drawn_in(&html, "title"), Some("All doctors, page 1"));
}

#[tokio::test]
async fn a_search_links_to_the_canonical_url_of_each_doctor_of_its_page_and_to_the_next_page() {
    let clinic = clinic_with_cardiologists(DOCTORS_ON_A_PAGE + 1);
    let mut links = links_to_doctors(1..=DOCTORS_ON_A_PAGE);
    links.push(link_with_relation("next", "/doctors?page=2", "Next"));

    assert_eq!(
        links_drawn_in_the_outlet_of_the_home_at(&clinic, "/doctors").await,
        links
    );
}

#[tokio::test]
async fn a_page_between_the_first_and_the_last_links_to_the_previous_and_to_the_next() {
    let clinic = clinic_with_cardiologists(2 * DOCTORS_ON_A_PAGE + 1);
    let mut links = links_to_doctors(DOCTORS_ON_A_PAGE + 1..=2 * DOCTORS_ON_A_PAGE);
    links.push(link_with_relation("prev", "/doctors", "Previous"));
    links.push(link_with_relation("next", "/doctors?page=3", "Next"));

    assert_eq!(
        links_drawn_in_the_outlet_of_the_home_at(&clinic, "/doctors?page=2").await,
        links
    );
}

#[tokio::test]
async fn the_last_page_of_a_search_links_to_the_previous_page_and_to_no_next_one() {
    let clinic = clinic_with_cardiologists(2 * DOCTORS_ON_A_PAGE + 1);

    assert_eq!(
        links_drawn_in_the_outlet_of_the_home_at(&clinic, "/doctors?page=3").await,
        [
            link_to_doctor(2 * DOCTORS_ON_A_PAGE + 1),
            link_with_relation("prev", "/doctors?page=2", "Previous"),
        ]
    );
}

#[tokio::test]
async fn a_last_page_that_is_full_links_to_no_next_one() {
    let clinic = clinic_with_cardiologists(DOCTORS_ON_A_PAGE);

    assert_eq!(
        links_drawn_in_the_outlet_of_the_home_at(&clinic, "/doctors").await,
        links_to_doctors(1..=DOCTORS_ON_A_PAGE)
    );
}

#[tokio::test]
async fn the_search_of_a_specialty_finds_only_its_doctors() {
    let clinic =
        clinic_whose_doctors_numbered_from_1_are_of(&[Cardiology, Dermatology, Cardiology]);

    assert_eq!(
        links_drawn_in_the_outlet_of_the_home_at(&clinic, "/doctors?specialty=dermatology").await,
        [link_to_doctor(2)]
    );
}

#[tokio::test]
async fn the_pages_of_the_search_of_a_specialty_link_to_one_another_with_that_specialty() {
    let clinic = clinic_with_cardiologists(DOCTORS_ON_A_PAGE + 1);

    assert_eq!(
        url_of_the_relation(
            &links_drawn_in_the_outlet_of_the_home_at(&clinic, "/doctors?specialty=cardiology")
                .await,
            "next"
        )
        .as_deref(),
        Some("/doctors?specialty=cardiology&page=2")
    );
    assert_eq!(
        url_of_the_relation(
            &links_drawn_in_the_outlet_of_the_home_at(
                &clinic,
                "/doctors?specialty=cardiology&page=2"
            )
            .await,
            "prev"
        )
        .as_deref(),
        Some("/doctors?specialty=cardiology")
    );
}

#[tokio::test]
async fn a_search_draws_what_was_searched() {
    let clinic = clinic_with_cardiologists(DOCTORS_ON_A_PAGE + 1);
    let html = html_drawn_at(&clinic, "/doctors?specialty=cardiology&page=2").await;

    assert_eq!(text_drawn_in(&html, "title"), Some("Cardiology, page 2"));
    assert_eq!(text_drawn_in(&html, "h1"), Some("Cardiology"));
    assert_eq!(
        text_drawn_in(drawn_in_the_outlet_of_the_home(&html), "p"),
        Some("Page 2")
    );
}

#[tokio::test]
async fn the_search_of_no_specialty_is_drawn_as_all_doctors() {
    let clinic = clinic_with_cardiologists(1);
    let html = html_drawn_at(&clinic, "/doctors").await;

    assert_eq!(text_drawn_in(&html, "title"), Some("All doctors, page 1"));
    assert_eq!(text_drawn_in(&html, "h1"), Some("All doctors"));
}

#[tokio::test]
async fn a_doctor_is_drawn_with_the_name_of_its_specialty() {
    let clinic = clinic_whose_doctors_numbered_from_1_are_of(&[Dermatology]);
    let html = html_drawn_at(&clinic, "/doctors").await;

    assert_eq!(
        text_drawn_in(drawn_in_the_outlet_of_the_home(&html), "li"),
        Some("<a href=\"/doctors/1\">Doctor 1</a>, Dermatology")
    );
}

#[tokio::test]
async fn the_first_page_asked_for_by_its_number_gives_the_canonical_url_that_holds_no_page() {
    let clinic = clinic_with_cardiologists(1);

    assert_eq!(
        canonical_url_of_what_the_search_at_finds(&clinic, "/doctors?specialty=cardiology&page=1")
            .await,
        "/doctors?specialty=cardiology"
    );
}

#[tokio::test]
async fn the_first_page_asked_for_by_its_number_is_drawn_as_the_first_page_is() {
    let clinic = clinic_with_cardiologists(DOCTORS_ON_A_PAGE + 1);

    assert_eq!(
        answer_of_get(&clinic, "/doctors?page=1").await,
        answer_of_get(&clinic, "/doctors").await
    );
}

#[tokio::test]
async fn only_a_page_with_no_doctor_says_so() {
    let clinic = clinic_with_cardiologists(1);
    let says_no_doctor = |html: String| html.contains("<p>No doctors on this page.</p>");

    assert!(says_no_doctor(
        html_drawn_at(&clinic, "/doctors?specialty=dermatology").await
    ));
    assert!(!says_no_doctor(html_drawn_at(&clinic, "/doctors").await));
}

#[tokio::test]
async fn a_search_that_finds_no_doctor_answers_200_with_no_link_in_the_outlet_of_the_home() {
    let clinic = clinic_with_cardiologists(1);

    assert_eq!(
        links_drawn_in_the_outlet_of_the_home_at(&clinic, "/doctors?specialty=dermatology").await,
        []
    );
}

#[tokio::test]
async fn a_page_past_the_last_answers_200_with_no_doctor_and_no_next_page() {
    let clinic = clinic_with_cardiologists(1);

    assert_eq!(
        links_drawn_in_the_outlet_of_the_home_at(&clinic, "/doctors?page=2").await,
        [link_with_relation("prev", "/doctors", "Previous")]
    );
}

#[tokio::test]
async fn the_largest_page_number_answers_200_with_no_doctor_and_no_next_page() {
    let clinic = clinic_with_cardiologists(1);

    assert_eq!(
        links_drawn_in_the_outlet_of_the_home_at(&clinic, "/doctors?page=18446744073709551615")
            .await,
        [link_with_relation(
            "prev",
            "/doctors?page=18446744073709551614",
            "Previous"
        )]
    );
}

#[tokio::test]
async fn a_specialty_the_clinic_does_not_have_answers_404() {
    let clinic = clinic_with_cardiologists(1);
    let (status, _) = answer_of_get(&clinic, "/doctors?specialty=astrology").await;

    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn page_zero_answers_404() {
    let clinic = clinic_with_cardiologists(1);
    let (status, _) = answer_of_get(&clinic, "/doctors?page=0").await;

    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_doctor_is_drawn_inside_the_home_with_its_specialty_and_its_name_as_the_title() {
    let clinic = clinic_whose_doctors_numbered_from_1_are_of(&[Cardiology, Dermatology]);
    let home = html_drawn_at(&clinic, "/").await;
    let html = html_drawn_at(&clinic, "/doctors/2").await;

    assert_eq!(
        drawn_in_the_outlet_of_the_home(&html),
        "<h1>Doctor 2</h1><p>Dermatology</p>"
    );
    assert_eq!(text_drawn_in(&html, "title"), Some("Doctor 2"));
    assert_eq!(
        drawn_around_the_outlet_of_the_home_but_for_the_title(&html),
        drawn_around_the_outlet_of_the_home_but_for_the_title(&home)
    );
}

#[tokio::test]
async fn the_url_of_each_doctor_a_search_links_to_answers_200_with_that_doctor() {
    let clinic = clinic_with_cardiologists(DOCTORS_ON_A_PAGE);

    for doctor in links_drawn_in_the_outlet_of_the_home_at(&clinic, "/doctors").await {
        let html = html_drawn_at(&clinic, &doctor.url).await;

        assert_eq!(text_drawn_in(&html, "h1"), Some(doctor.text.as_str()));
    }
}

#[tokio::test]
async fn a_doctor_the_clinic_does_not_have_answers_404_with_the_failure_and_its_title() {
    let clinic = clinic_with_cardiologists(1);

    let (status, html) = answer_of_get(&clinic, "/doctors/99").await;

    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(text_drawn_in(&html, "title"), Some("Not Found"));
    assert_eq!(
        text_drawn_in(&html, "main"),
        Some("<h1>Not Found</h1><p>doctor 99 was not found</p>")
    );
}

#[tokio::test]
async fn the_failure_page_draws_the_name_of_the_clinic_and_no_link() {
    let clinic = clinic_with_cardiologists(1);

    let (_, html) = answer_of_get(&clinic, "/doctors/99").await;

    assert_eq!(
        text_drawn_in(&html, "header"),
        Some(format!("<strong>{SEASIDE_CLINIC}</strong>").as_str())
    );
    assert_eq!(links_drawn_in(&html), []);
}

#[tokio::test]
async fn the_failure_page_shares_its_layout_with_the_home() {
    let clinic = clinic_with_cardiologists(1);
    let home = html_drawn_at(&clinic, "/").await;

    let (_, failure) = answer_of_get(&clinic, "/doctors/99").await;

    assert!(failure.starts_with("<!DOCTYPE html>"), "{failure}");
    assert_eq!(
        drawn_by_the_layout_alone(&failure),
        drawn_by_the_layout_alone(&home)
    );
}

fn url_of_the_search(specialty: Option<Specialty>, page: u64) -> String {
    let page = PageNumber::from_url_text(&page.to_string()).unwrap();
    DoctorsUrl::of(DoctorsSearch { specialty, page })
        .printed()
        .to_string()
}

fn a_specialty() -> impl Strategy<Value = Specialty> {
    select(Specialty::ALL.to_vec())
}

proptest! {
    #[test]
    fn following_next_from_the_first_page_finds_each_doctor_searched_once_and_each_page_links_back_to_the_one_before(
        specialties in vec(a_specialty(), 0..4 * DOCTORS_ON_A_PAGE),
        searched in option::of(a_specialty()),
    ) {
        let clinic = clinic_whose_doctors_numbered_from_1_are_of(&specialties);
        let doctors_searched: Vec<Link> = (1..)
            .zip(&specialties)
            .filter(|(_, specialty)| searched.is_none_or(|searched| **specialty == searched))
            .map(|(doctor, _)| link_to_doctor(doctor))
            .collect();
        let first_page = url_of_the_search(searched, 1);

        let runtime = Runtime::new().unwrap();
        runtime.block_on(async {
            let mut doctors_found = Vec::new();
            let mut page_before = None;
            let mut page = Some(first_page);
            while let Some(url) = page {
                let html = html_drawn_at(&clinic, &url).await;
                let links = links_drawn_in(drawn_in_the_outlet_of_the_home(&html));
                prop_assert_eq!(canonical_url_of_what_the_search_at_finds(&clinic, &url).await, url.clone());
                prop_assert_eq!(url_of_the_relation(&links, "prev"), page_before);
                page = url_of_the_relation(&links, "next");
                doctors_found.extend(links_to_a_doctor(links));
                page_before = Some(url);
            }
            prop_assert_eq!(doctors_found, doctors_searched);
            Ok(())
        })?;
    }

    #[test]
    fn the_home_draws_around_every_page_of_every_search_what_it_draws_around_its_own_content(
        specialties in vec(a_specialty(), 0..2 * DOCTORS_ON_A_PAGE),
        searched in option::of(a_specialty()),
        page in 1..4_u64,
    ) {
        let clinic = clinic_whose_doctors_numbered_from_1_are_of(&specialties);

        let runtime = Runtime::new().unwrap();
        let home = runtime.block_on(html_drawn_at(&clinic, "/"));
        let search = runtime.block_on(html_drawn_at(&clinic, &url_of_the_search(searched, page)));

        prop_assert!(search.starts_with("<!DOCTYPE html>"), "{}", search);
        prop_assert_eq!(
            links_drawn_in(&drawn_around_the_outlet_of_the_home_but_for_the_title(&search)),
            links_of_the_home_to_itself_and_to_each_search()
        );
        prop_assert_eq!(
            drawn_around_the_outlet_of_the_home_but_for_the_title(&search),
            drawn_around_the_outlet_of_the_home_but_for_the_title(&home)
        );
    }
}
