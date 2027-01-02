# htmx-rust

A library for server-rendered Rust web apps enhanced with htmx, built on HTTP and REST: a request is a URL and a method, and the answer is HTML.

The rules each word is held to, and the reasons for them, are in the [decision records](docs/adr).

## Language

**URL**:
Where a resource is found: it locates a resource and does not identify it.
_Avoid_: Identifier, identity

**URN**:
What identifies a resource, wherever it is found.
_Avoid_: Id, key

**URL pattern**:
What a URL type describes its URLs with, once: the segments of their path, each a text or a parameter, and the parameters of their query.
_Avoid_: Template, path (the path is only the part before the query)

**Parameter**:
A piece of a URL that changes from one URL to another of the same type: a segment of its path, such as the doctor in `/doctors/7`, or a named value of its query, such as the page in `/doctors?page=2`. It has a type.
_Avoid_: Variable, capture

**Resource**:
What a URL locates, as a use case returns it: a read model, an aggregate, an entity.
_Avoid_: Model, data, props

**Canonical URL**:
The preferred one among the URLs a resource is found at, given by the resource.
_Avoid_: Self (the URL of the request), permalink

**Related URL**:
A URL that what a use case returned, a resource or a failure, or any part of it gives with a relation and only when its state allows it: the next page of what a search found, the doctor of an appointment.
_Avoid_: Action

**Relation**:
What a related URL is to what gives it, such as `next` or `up`. It is its name, the one a view writes in `rel`.
_Avoid_: Rel, link type

**Route**:
What an app gives the library for each URL type it answers: the type, at its path, with what answers each method there.
_Avoid_: Mapping, binding, registration

**Controller**:
What answers one method at one URL.
_Avoid_: Handler, action, endpoint

**Failure**:
What a controller gives in the place of a resource, one type for every method: it says what happened, and gives all the information the app can provide to fix it. It is one of two things: the error of a use case that failed, whole, whose kind gives the status of the answer, with its related URLs, given as a resource gives its own; or a rejected form, with what is wrong with each field and with the form as a whole, and what was typed. It is found at no URL, so it is no resource.
_Avoid_: Error (one of the two things a failure is), exception

**Public failure**:
The part of a failure that may be disclosed to a user, copied out of it: what its error displays, its kind, whether and when to retry, and its related URLs. It is what the view of a failure is made from.
_Avoid_: Client failure (reads as a `4xx`), exposed failure (reads as a leak)

**Rejected form**:
The failure of a form the user can correct: what is wrong with each of its fields, and with the form as a whole. It answers `422` and is drawn where the form was, with what was typed, never in the failure page.
_Avoid_: Validation error, form error, invalid form

**Presenter**:
What turns the resource a use case returned into an answer.
_Avoid_: Responder, renderer

**Answer**:
What a request is answered with: a status, its headers, a `Location` among them when the status needs one, and HTML when there is something to show.
_Avoid_: Outcome, result

**View**:
What draws resources as HTML, their state and their URLs, or a public failure. It gives the title of the document when it is the innermost view drawn.
_Avoid_: Page (the one page is the failure page), screen, section, template. Layout: a layout is how a view arranges its space (columns, a grid, a collapsible panel), which is the app's own markup

**Outlet**:
The one place in a view where another view is drawn: the URL decides which, not the code that uses the view. The view says where it is, and what it draws there when no view is drawn inside it.
_Avoid_: Slot, frame, placeholder

**Failure page**:
The one page an app has for every failure that is an error. It is only the whole document around the view of the failure, with an outlet where that view is drawn: it does not make that view.
_Avoid_: Error page, error view, fallback
