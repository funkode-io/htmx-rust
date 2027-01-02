use crate::Html;

/// What draws the resources it holds as HTML: their state and their URLs. The view of a
/// failure holds in their place what a user may be shown of it
/// ([`PublicFailure`](crate::PublicFailure)).
///
/// It draws only itself. The library draws views one inside another: a view says where the
/// view inside it goes, its outlet, and what it draws there when no view is inside it.
///
/// ```
/// use htmx_rust::{Html, Outlet, View};
///
/// pub struct DoctorView { doctor: u64 }
///
/// impl View for DoctorView {
///     fn title(&self) -> String {
///         format!("Doctor {}", self.doctor)
///     }
///
///     fn draw(&self, outlet: &Outlet) -> Html {
///         let appointment = match outlet.drawn_inside() {
///             Some(appointment) => appointment.as_str(),
///             None => "<p>No appointment chosen</p>",
///         };
///         Html::trusted(format!("<h1>Doctor {}</h1><section>{appointment}</section>", self.doctor))
///     }
/// }
///
/// let view = DoctorView { doctor: 7 };
///
/// assert_eq!(
///     view.draw(&Outlet::with_nothing_inside(view.title())).as_str(),
///     "<h1>Doctor 7</h1><section><p>No appointment chosen</p></section>"
/// );
/// assert_eq!(
///     view.draw(&Outlet::with(Html::trusted("<p>Appointment 3</p>"), "Appointment 3")).as_str(),
///     "<h1>Doctor 7</h1><section><p>Appointment 3</p></section>"
/// );
/// ```
pub trait View {
    /// The title of the document when this is the innermost view drawn: the view of the URL
    /// the request asks for.
    fn title(&self) -> String;

    /// What this view draws, with what `outlet` holds at the one place where another view is
    /// drawn inside this one. What it draws holds the HTML drawn inside it as it received it,
    /// or the request is answered `500`. A view no other is ever drawn inside does not read
    /// `outlet`.
    fn draw(&self, outlet: &Outlet) -> Html;
}

/// The one place in a view where another view is drawn, as the library gives it to that view:
/// with what is drawn there for this request, if anything.
#[derive(Clone)]
pub struct Outlet {
    title_of_innermost_view: String,
    drawn_inside: Option<Html>,
}

impl Outlet {
    /// The outlet of a view when the request asks for that view itself, whose title is
    /// `title_of_its_view`.
    pub fn with_nothing_inside(title_of_its_view: impl Into<String>) -> Self {
        Self {
            title_of_innermost_view: title_of_its_view.into(),
            drawn_inside: None,
        }
    }

    /// The outlet of a view when `drawn_inside` is what the view inside it drew.
    pub fn with(drawn_inside: impl Into<Html>, title_of_innermost_view: impl Into<String>) -> Self {
        Self {
            drawn_inside: Some(drawn_inside.into()),
            ..Self::with_nothing_inside(title_of_innermost_view)
        }
    }

    /// The title of the innermost view drawn for this request, which the view that draws
    /// `<title>` writes there.
    pub fn title_of_innermost_view(&self) -> &str {
        &self.title_of_innermost_view
    }

    /// What is drawn in this outlet for this request. None when the request asks for the view
    /// of this outlet itself, which then draws there what it draws by default.
    pub fn drawn_inside(&self) -> Option<&Html> {
        self.drawn_inside.as_ref()
    }

    pub(crate) fn into_title_of_innermost_view(self) -> String {
        self.title_of_innermost_view
    }

    pub(crate) fn what_is_drawn_inside_is_held_by(&self, drawn_around_it: &Html) -> bool {
        self.drawn_inside
            .as_ref()
            .is_none_or(|drawn_inside| drawn_around_it.as_str().contains(drawn_inside.as_str()))
    }
}
