# A failure is drawn where the form was, at its `up`, or in the one failure page of the app

A controller gives a resource or a failure ([ADR 7](0007-a-controller-a-presenter-and-a-view-each-do-one-thing.md)), and a failure is one type, for GET and for POST. A failure says what happened, and gives all the information the app can provide to fix it. It is one of two things:

- **An error**, that of a use case that failed: the `Error` of [`actionable-error`](https://docs.rs/actionable-error), with no error type for each resource, and its related URLs, given as a resource gives its own ([ADR 2](0002-a-url-is-a-type-that-locates-a-resource.md)).
- **A rejected form**: what is wrong with each field of a form, and with the form as a whole, with what was typed. Forms are sent with both methods ([ADR 5](0005-forms-use-get-and-post-with-http-semantics.md)), so a GET rejects its form as a POST does, and one type of failure serves both.

A rejected form answers `422` and is drawn where the form was, in the place of the view that holds it, with what was typed ([ADR 5](0005-forms-use-get-and-post-with-http-semantics.md)). It is never drawn in the failure page: a form the user can correct must come back with what was typed, which a failure page cannot show.

The kind of an error gives the status of the answer, in the library: `InvalidInput` `400`, `Unauthorized` `401`, `Forbidden` `403`, `NotFound` `404`, `Conflict` `409`, `BusinessRuleViolation` `422`, `RateLimited` `429`, `Internal` `500`, `Unavailable` and `Busy` `503`. A new kind does not compile until it has a status.

A failure holds the whole error of its use case, and its `Debug` prints all of it, for a developer. What draws a failure receives another type, a public failure (`PublicFailure`): the part of the failure that may be disclosed to a user, copied out of it. That is what the error displays (`Display`), which holds nothing of an internal error, its kind, whether and when to retry, and its related URLs. What an error prints or holds for a developer (`Debug`, `message()`, its context, operation, location or source) is not in a public failure, so none of it can reach a user.

The app gives its routes one failure page for every error. It is only the document: the whole document around the view of a failure, with what that view drew in its outlet, under that view's title. The failure page names the view of a failure and does not make it: that view is the app's own, made from a public failure by the standard conversion (`From`), and the library draws it as any view ([ADR 8](0008-the-library-draws-views-inside-one-another.md)). An error drawn at its `up` is drawn with no failure page, so the page is not what makes the view. An app that gives no failure page does not compile, nor does one whose view of a failure is not made from a public failure, and the library has no failure page of its own ([ADR 3](0003-the-core-emits-no-markup.md)). The failure page is pure, as a view is ([ADR 7](0007-a-controller-a-presenter-and-a-view-each-do-one-thing.md)): it calls no use case, so it is drawn when none of them answers. A document that does not hold what the view of the failure drew answers `500`.

The first failure ends what was being drawn, and its status is the status of the answer. Where an error is drawn depends on its status, and is the same for the error of the URL the client requested and for the error of an `up` of a resource: the same error is drawn the same way whichever URL reached it.

- **A `5xx` or a `429`** is drawn in the failure page, and no other use case is called: the app is failing, or asked for fewer requests.
- **Any other `4xx`** is drawn in the outlet of the view at its `up`, as a resource is ([ADR 8](0008-the-library-draws-views-inside-one-another.md)): the request was wrong, and the app works, so the views around it can be drawn. One that gives no `up` is drawn in the failure page.
- **When a use case on the way up of an error fails too**, the first error, with its status, is drawn in the failure page: the views around it cannot be drawn.

HTTP requires a `WWW-Authenticate` header of a `401` ([RFC 9110, section 15.5.2](https://www.rfc-editor.org/rfc/rfc9110.html#section-15.5.2)). The layer of the app that signs in adds it: sign-in is the app's ([ADR 5](0005-forms-use-get-and-post-with-http-semantics.md)).

A redirect is not drawn: it is sent to the browser. An empty result is not a failure: it answers 200 and the view draws it as ordinary content, such as "nothing found" for a search or a filter that matches nothing.

## Considered Options

- **A type and a view for each way a resource can fail** (`DoctorNotFound`), drawn by its presenter where the view of the resource would have been: a lot of work that says no more than the kind and the message of an error.
- **A type of failure for each method** (`GetFailure`, `PostFailure`): a GET has forms too, and two types are more to learn.
- **A type of failure with the type of the form as a parameter**: it reads differently with a form and without one.
- **A third case beside `Ok` and `Err` in what a controller returns**: `?` works on a type of the library only through `Try`, which stable Rust does not have.
- **One type for what a controller returns and for what draws a failure**: with the whole error in it, only a comment keeps from a user what is for a developer; with the public part alone, a failure does not hold what caused it. No one name is true of both.
- **`ClientFailure` or `ExposedFailure` as the name of a public failure**: the first reads as a `4xx` ([RFC 9110, section 15.5](https://www.rfc-editor.org/rfc/rfc9110.html#section-15.5), "Client Error 4xx"), the second as a leak.
- **Every error in the failure page**: a request that was wrong would lose the views around it, though the app works.
- **A failure page that makes the view of a failure**: an error drawn at its `up` has no failure page around it, and a page would have to know of a failure to draw a document.
- **A failure page of the library, for an app that gives none**: a new app would work sooner, but the core would write HTML ([ADR 3](0003-the-core-emits-no-markup.md)).
- **A `401` without `WWW-Authenticate` refused or reported by the library**: a layer adds the header after the library answered, so the library cannot see it.
- **`204 No Content` for a search that finds nothing**: a 204 has no body (RFC 9110), so the browser keeps the page it was on and htmx swaps nothing: the reader would go on seeing the results of the search before. The answer has content to show, the search form and "nothing found", so it is a 200.
- **A view that can fail**: it would have to load what it draws, so it could not be a pure function of what it receives ([ADR 7](0007-a-controller-a-presenter-and-a-view-each-do-one-thing.md)).
