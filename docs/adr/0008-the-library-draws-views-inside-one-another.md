# The library draws views inside one another, following the `up` link

A view draws only what goes inside the outlet it is drawn in and knows nothing of what is around it, so one view can be shown in more than one container. Putting views together is the library's work: the view of what a use case returned is drawn in the outlet of the view shown at its `up` link, and so on until there is no `up`: that view is the whole document.

The `up` link is given by what the use case returned ([ADR 2](0002-a-url-is-a-type-that-locates-a-resource.md)), a failure included: a missing appointment of a doctor gives that doctor as its `up`, as the appointment does, so the views around a failure are known ([ADR 4](0004-a-failure-is-drawn-where-the-form-was-at-its-up-or-in-the-failure-page-of-the-app.md)).

Like every related URL, `up` is given only when the state allows it: what gives none is answered with its view alone. Only what a use case returned knows its `up`, so the library follows the way up while the request is served, from the view requested outwards: it asks the app for each `up` as a GET of its own, with the headers that were sent, so the routes and the layers of the app answer it as they answer a client. A URL type can be on its own way up, such as a folder inside a folder.

A view places its outlet in its own markup, with what it draws there when no view is inside it (`Outlet`). It gives its title as text, and the view that draws `<title>` writes the title of the innermost view, which the library gives it with its outlet.

What the app answers for an `up` that is no view, such as the redirect of a layer that asks to sign in or the `404` of a URL with no route, is the answer the client receives, and so is an answer a layer made other than `200`. axum's `OriginalUri` stays the URL the client requested, so such a layer can lead back to it. A document with no failure is sent with the headers answered to the URL requested, but for those that describe the body, and with the `Vary` of both: the client asked for that URL, and the views around it only complete the page.

A use case that fails ends what was being drawn, on the way up too. The client receives the answer of the first failure, whole: its status, its headers and its body, at the URL the client requested, with no redirect to the URL that failed. What had been answered before it, the view requested and the views inside, is not sent, and neither are its headers. A header says something of the answer it came with, as `WWW-Authenticate` does of a `401` and `Retry-After` of a `503`, so the status and the headers are those of one answer; and how the server builds an answer is its own matter.

Where a failure is drawn is for [ADR 4](0004-a-failure-is-drawn-where-the-form-was-at-its-up-or-in-the-failure-page-of-the-app.md) to say. The way up goes on from an error drawn at its own `up`: the document that holds it is sent with the status and the headers of that error's answer, but for those that describe the body, which are the document's, and with the `Vary` of every answer that made it. The way up ends at a failure drawn in the app's failure page: no `up` above is asked for. When a use case fails on the way up of an error, the answer is still the first error's, with its status and its headers, and the error is drawn in that page.

The app ends its router with the call that follows the way up (`drawing_views_inside_one_another`): what is added before it answers every `up`, and a layer added after it runs once for the request. A way up that cannot be drawn is known only while the app runs, and answers `500`: an `up` when the router does not end with that call, or one longer than `http` holds in a URI; a view on the way up whose HTML does not hold what is drawn inside it; and more than 16 views one inside another, which a way up that leads back to itself always is.

## Considered Options

- **A redirect to the URL that failed, with the URL requested as a parameter**: HTTP has nothing to carry it, the library would write a URL by hand ([ADR 2](0002-a-url-is-a-type-that-locates-a-resource.md)), and the user would lose the URL they asked for.
- **Nesting read from the path** (the first part is one view, each further part a view inside it): forces a detail view to be drawn inside the list's view, which is the app's choice to make.
- **A URL that gives its `up` link itself**: it could do so only from the pieces of its path, which is nesting read from the path again. `/folders/5` does not say which folder it is in: only the folder knows.
- **A tree declared top-down in one place**: a URL would depend on where it was mounted, and could not print itself ([ADR 2](0002-a-url-is-a-type-that-locates-a-resource.md)).
- **An `up` that every state must give**: no link can be required of a resource but the URL it is found at. Its state decides the others, `up` included.
- **The way up known to the compiler**, with the URL type of an `up` in the type of what gives it: whether there is an `up` depends on the state, so the library asks for it while the app runs anyway. It takes a type that says there is no `up`, allows one URL type for each `up`, and refuses a URL type on its own way up.
- **A table of controllers by URL type, which the library calls for an `up`**: it repeats what the router does, and no layer over the route of an `up` runs.
- **The way up followed inside the router the library builds**: axum applies the layers of a router to each route, after routing, so one there can ask only its own route again; and a layer the app adds later would not answer an `up`.
- **A way up that leads back to itself found by remembering its URLs**: the limit on the views drawn one inside another already stops it, and a way up that long is wrong whether it repeats or not.
- **A view with an outlet as a second trait, or a second function of a view**: what a view draws around its outlet is the same whether a view is inside it or not, and it would be written or called twice.
- **The head drawn as HTML by each view**: the title is the one piece of the head every view has, and text is enough for it. What else a head holds, such as a canonical link, gets a way of its own when an app needs it.
- **A view that draws what is around it**: the same view could not be shown in two containers, such as a wide screen and a narrow one.
