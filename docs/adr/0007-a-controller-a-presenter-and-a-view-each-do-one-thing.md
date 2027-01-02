# A controller, a presenter and a view each do one thing

A controller answers one method at one URL: it receives its URL and the whole request, calls one use case and is the only piece that waits. It returns the resource the use case returned, or a failure, which is one type for every method ([ADR 4](0004-a-failure-is-drawn-where-the-form-was-at-its-up-or-in-the-failure-page-of-the-app.md)). A presenter turns the resource into a status, a `Location` and a view when there is something to show; it receives no failure, cannot fail and writes no URL by hand. A view holds only resources, or the public failure it is the view of, and draws their state and their URLs, with what the library gives it for its outlet ([ADR 8](0008-the-library-draws-views-inside-one-another.md)), and with the URL the client requested, which the library gives it too ([ADR 2](0002-a-url-is-a-type-that-locates-a-resource.md)); it is pure: it does not wait, cannot fail, and sees neither the request nor the application's state.

The controller and the presenter of one method at a URL are the two functions of one trait, implemented on the URL type (`Get`): the library finds them by type, with nothing looked up while a request is served, and neither can be written without the other. A view is a type that holds the resources it draws: the presenter chooses it and the library draws it.

## Considered Options

- **A presenter that receives the failure, or its URL**: the kind of the error gives the status and the view of a failure is made from its public failure ([ADR 4](0004-a-failure-is-drawn-where-the-form-was-at-its-up-or-in-the-failure-page-of-the-app.md)), and no use of the URL was found but for a failure.
- **A view that loads what it draws**: it waits, can fail and needs the application's state, so it is not a function of the resources it receives.
- **The result of the use case handed straight to a view**: enough when one view draws one resource, but something must still choose the status and choose between a redirect and a view.
- **A controller added as a function at a path**, as in axum: the library would find it in a table for every request, and one that is missing would be found only while the app runs.
- **A trait for the presenter apart from the controller's**: a method at a URL always has both, and two traits let one be forgotten.
- **A view as a function the presenter calls**: the presenter would run after everything inside its view is drawn, and would handle what goes in the outlet.
- **Handler functions** as in plain axum: one function reads the request, loads, chooses the status and draws, and none of the four can be held to its own rule.
