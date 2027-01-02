# htmx-rust

Server-rendered Rust web apps with [htmx](https://htmx.org) and [axum](https://github.com/tokio-rs/axum), built on how the web already works: every URL locates a resource, the server answers with HTML, and links and forms are the only way to move.

**Status: being built**, one small step at a time ([the plan](https://github.com/funkode-io/htmx-rust/issues/37)). Today a URL answers GET: the [demo's home](https://github.com/funkode-io/htmx-rust/blob/main/demo/src/home.rs) shows its URL type, controller, resource, presenter and view. A URL type describes its URLs once, in a pattern of typed pieces, and they are printed and read from that one description. A path with parameters is answered: the controller receives its URL, another spelling of a path (`/doctors/007`) answers `308` to the one the library prints, and a path that does not read as a URL answers `404`. A URL type names the parameters of its query too (`/doctors?name=smith&page=2`): the query of a request is read in any order and left as it was sent, and one that does not read as a URL answers `404`. What a use case returns on success is a `Resource`: it gives its canonical URL, which a view links to, and its related URLs, through one function that receives the relation (`Related`, with `Relation::NEXT` or `Relation::UP`). The demo [searches its doctors](https://github.com/funkode-io/htmx-rust/blob/main/demo/src/doctors.rs) with all of that: the search is a URL type with a query, and what it found links to each doctor and to the next page. Views are drawn inside one another: the view of what gives an `up` is drawn in the outlet of the view at that URL, which the library asks the app for as a request of its own, up to 16 views one inside another, and the title of the innermost view is the title of the document. A use case can fail: its controller returns a `Failure`, which holds the `Error` of [`actionable-error`](https://docs.rs/actionable-error) the use case gave, the kind of that error gives the status of the answer, and what a user may be shown of the failure, a `PublicFailure`, is drawn in the one `FailurePage` the app gives its routes. The library has no failure page of its own, and an app that gives none does not compile. Today a failure is always an error, every one is drawn in that page with no other use case called, and a failure gives no related URL. The demo [draws a doctor](https://github.com/funkode-io/htmx-rust/blob/main/demo/src/doctor.rs) inside its home, and answers `404` in its [failure page](https://github.com/funkode-io/htmx-rust/blob/main/demo/src/failure_page.rs) to one it does not have. A rejected form, the related URLs of a failure, a `4xx` drawn in the outlet of the view at its `up`, the URL the client requested given to what draws HTML, a presenter that answers anything but `200`, POST and htmx are not built yet.

## How a request is answered

A request is a URL and a method. Each kind of URL is a type that describes its URLs in a pattern, their path and the parameters of their query, and the app names the URL types it answers: the library builds a plain `axum::Router` from them.

The library decides neither precedence nor exclusivity between routes: axum does. `/doctors/new` beside `/doctors/{doctor}` are two routes, and axum says which one answers `/doctors/new`. What axum refuses, two routes at one place such as `/doctors/{doctor}` for two URL types, the app receives as an error that names both types and the lines that added them, when it builds its router. What the library can know sooner, the compiler says: a URL type whose path holds a text segment that is empty, `.` or `..` does not compile. `cargo build`, `cargo test` and `cargo run` say so; `cargo check` does not.

1. A **controller** answers that method at that URL. It receives its URL and the request, calls one use case of the app, and returns its resource or a failure. It and the presenter are the two functions of one trait implemented on the URL type, such as `Get`.
2. The use case returns a **resource**: a read model, an aggregate, an entity. A resource says where it is found and what can be reached from it: its canonical URL (`Resource`), and its related URLs (`Related`), each by a relation such as the library's `Relation::NEXT` or the app's own `CANCEL`.
3. A **presenter** turns the resource into a status, a `Location` and a view when there is something to show.
4. A **view** is a type that holds the resources the presenter gives it, and draws them: their state and their URLs. It gets a URL only from what a use case returned, a resource or a failure, or it is the URL the client requested, which the library gives it: it makes none. It is pure: it does not wait and cannot fail. It gives its title, and says where its outlet is: the one place where another view is drawn inside it, and what it draws there when none is (`Outlet`).
5. The library draws that view inside the views around it: when the resource gives an `up` (`Relation::UP`), the library asks the app for that URL as a GET of its own, so its routes and its layers answer it, draws the view in the outlet of the one answered, and so on until no `up` is given. The app ends its router with `.drawing_views_inside_one_another()` for that. With htmx it will send only the part a click asked for.
6. A **failure** is what a controller returns in the place of a resource: it says what happened, and gives all the information the app can provide to fix it. It is an error or a rejected form, and today it is the error of a use case that failed: the `Error` of [`actionable-error`](https://docs.rs/actionable-error), which `?` turns into the `Failure` the controller returns. The kind of the error gives the status, such as `404` for `NotFound` and `500` for `Internal` (`Failure::status_code` lists them all), and no presenter is called. The first failure ends what was being drawn, and the client receives the answer of that failure, whole. Today the library draws every failure in the app's **failure page** (`FailurePage`), the whole document, with the view of the failure in its outlet, and calls no other use case. The app writes that page once and gives it to its routes, `UrlRoutes::new(failure_page)`: the library has none of its own, and an app that gives none does not compile. A `Failure` holds the whole error, for the server, and its `Debug` prints all of it. The view of a failure is the app's, made from a `PublicFailure` by the standard conversion (`From`) and drawn as any view; the failure page names it and does not make it. A `PublicFailure` is the part that may be disclosed to a user: what the error displays (`Display`), which holds nothing of an internal error, its kind, and whether and when to retry. Nothing of the cause is in it. Not built yet: a `4xx` other than `429` drawn in the outlet of the view at its `up`, as a resource is, the related URLs of a failure, and a rejected form. HTTP requires a `WWW-Authenticate` header of a `401` ([RFC 9110, section 15.5.2](https://www.rfc-editor.org/rfc/rfc9110.html#section-15.5.2)): the app's sign-in layer adds it.

## REST, as it was meant

REST describes the web of pages, links and forms. htmx-rust holds an app to its constraints, so that refresh, back and forward, sharing a link and caching work without anyone building them.

| REST constraint | In htmx-rust |
|---|---|
| **Stateless**: a request carries all that is needed to understand it | The URL is the state. Nothing about what the browser shows lives in a session or in JavaScript memory. |
| **Identification of resources** | Every resource is found at a URL, and what a URL shows is the same on a click and on a refresh. |
| **Manipulation through representations** | The server sends HTML: the resource itself, ready to show, not data for the browser to assemble. |
| **Self-descriptive messages** | Real status codes. The kind of a use case's error gives the status: a missing resource is a 404, drawn in the outlet of the view at its `up`, or in the app's failure page. |
| **Hypermedia as the engine of application state** | Plain `<a href>` links and plain forms. A resource gives its own links, each with a relation and only when its state allows it, made from its URL types, not by hand. What draws HTML gets a URL only from what a use case returned, or it is the URL the client requested, which the library gives it. |
| **Cache** | One URL can answer with the whole document or with one part of it; every response says so (`Vary`), so caches stay correct. |
| **Code on demand** (optional) | htmx is an enhancement. Every link and form works without JavaScript. |

## Principles

- **URL as state.** The address bar always says what is on screen.
- **The server leads.** The server decides what each response contains; the browser shows it.
- **Fast.** No work per request that the types could do.
- **No panics.** What can fail returns an error.
- **Unopinionated core.** The core writes no HTML and chooses no styling. [maud](https://maud.lambda.xyz) is supported out of the box and can be switched off.
- **Ready for agents.** Few concepts, one way to do each thing, and mistakes caught by the compiler.

## Demo

`cargo run --package htmx-rust-demo`, then open <http://127.0.0.1:3000>.

The home links to the search of all doctors and of each specialty (`/doctors?specialty=cardiology`), and a search links to the doctors it found and to its next and previous pages. A search and a doctor (`/doctors/7`) are drawn inside the home's view, which is the whole document: their `up` is the home. A doctor the clinic does not have (`/doctors/99`) answers `404`, with "doctor 99 was not found" in the clinic's failure page. That page shares its layout with the home's view, and draws the name of the clinic and no link: a failure gives no related URL yet.

## Contributing

Run `git config core.hooksPath .githooks` once. Then:

- Every push runs the checks that CI runs.
- `git worktree add` gives the new worktree a copy-on-write copy of the primary checkout's `target/`, so its first build compiles only the workspace's crates. The primary checkout must have been built: with no `target/` there, nothing is copied.

## Documentation

- [Glossary](GLOSSARY.md): the words this project uses.
- [Decisions](docs/adr): why it is built the way it is.

## License

Licensed under the [MIT License](./LICENSE).
