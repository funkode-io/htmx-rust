use crate::Html;

/// What is drawn: a value that holds everything it shows, and how to draw it.
///
/// A view does not wait and cannot fail. It knows nothing of the request, of
/// the resource it is shown for or of the views around it: a presenter fills
/// it, links included, and the library puts it in the outlet of the view around
/// it. So one view can be shown for any resource.
///
/// ```
/// use htmx_rust::{Html, Outlet, View};
///
/// struct CatalogName {
///     name: String,
/// }
///
/// impl View for CatalogName {
///     fn title(&self) -> String {
///         self.name.clone()
///     }
///
///     fn render(&self, outlet: Outlet) -> impl Into<Html> {
/// #       #[cfg(feature = "maud")]
///         maud::html! {
///             h1 { (self.name) }
///             section id=(outlet.id) { (outlet.content) }
///         }
/// #       #[cfg(not(feature = "maud"))]
/// #       Html::default()
///     }
/// }
/// ```
pub trait View: Send + 'static {
    /// The title of this view, which every view around it receives when this
    /// one is the innermost shown.
    fn title(&self) -> String {
        String::new()
    }

    /// Draws the view. It returns an engine's output, such as maud markup, as
    /// it is.
    fn render(&self, outlet: Outlet) -> impl Into<Html>;
}

/// The place in a view where the view of the resource nested in its own is
/// shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outlet {
    /// The id to give the element that holds [`content`](Outlet::content).
    pub id: String,
    /// The nested view, drawn. Empty when nothing is nested.
    pub content: Html,
    /// The title of the innermost view shown.
    pub title: String,
}

/// A [`View`] of any type, as an outcome holds it.
pub(crate) trait Draw: Send {
    fn title(&self) -> String;
    fn draw(&self, outlet: Outlet) -> Html;
}

impl<V: View> Draw for V {
    fn title(&self) -> String {
        View::title(self)
    }

    fn draw(&self, outlet: Outlet) -> Html {
        self.render(outlet).into()
    }
}
