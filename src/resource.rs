use std::{
    any::type_name,
    fmt::{self, Display, Formatter},
    ops::Deref,
    sync::Arc,
};

use form_urlencoded::Serializer;
use serde::{Serialize, de::DeserializeOwned};

use crate::url::{self, Misdeclared};
pub(crate) use chain::Chain;

/// What a URL names, nested in its [`Parent`](Resource::Parent).
///
/// A resource's fields are what its own part of the URL carries: the
/// parameters its [`PATH`](Resource::PATH) names (`{catalog_id}` fills the
/// field `catalog_id`), and the query string for every other field. It holds
/// nothing of the resources it is nested in: their values are in the
/// [`ResourcePath`] it stands at. Each field holds a plain value, such as a
/// number, a string or an `Option` of one, or a `Vec` of them, which the query
/// string carries by repeating the field's name (`?tag=tea&tag=green`).
///
/// Every resource on the way down is read from the same fields of the URL, so
/// a field's name is used once on the way: a resource with a field named as one
/// of an ancestor's is an error when it is registered.
///
/// A resource says nothing of what answers a request to it, nor of what is
/// shown: those are its controllers ([`Get`](crate::Get), [`Post`](crate::Post)),
/// its presenters and the [`View`](crate::View) they choose.
pub trait Resource: Serialize + DeserializeOwned + Send + Sync + 'static {
    /// The resource this one is nested in, or [`NoParent`] for the root
    /// resource.
    type Parent: Parent;

    /// This resource's part of the path, which follows its ancestors' parts. A
    /// parameter is a field's name in braces, as in `"/catalogs/{catalog_id}"`,
    /// and every parameter is a field of this resource.
    ///
    /// The parts are joined as they are, except that a part's last `/` gives
    /// way to a next part that starts with one: a resource at `"/activity"`
    /// nested in one at `"/"` is at `/activity`.
    ///
    /// Only the root resource has no part: it is at `/`. A resource nested in
    /// another adds a part, so its address is its own; one that adds none is
    /// an error when it is registered.
    const PATH: &'static str = "";

    /// The path of this resource where its ancestors carry nothing: each is
    /// its `Default`, so a link to a resource at the top does not name the
    /// root resource. A resource below it is reached with [`ResourcePath::to`].
    ///
    /// A resource whose parent needs a value has no path of its own:
    ///
    /// ```compile_fail,E0277
    #[doc = include_str!("doctest_resources.txt")]
    /// Item { item_id: 3 }.path();
    /// ```
    ///
    /// It is not for a resource to define.
    fn path(self) -> ResourcePath<Self>
    where
        Above<Self>: Default,
    {
        ResourcePath::new(self, Default::default())
    }
}

/// Where a resource stands: the resource and, above it, the path of its
/// parent, up to the root resource. It prints as the URL that names the
/// resource there, and a request to that URL is parsed back into the same path.
///
/// A path starts from a resource value ([`Resource::path`]) and goes down with
/// [`to`](ResourcePath::to); a controller and a presenter are handed the one
/// their resource stands at. There is no other way to a URL, so a link cannot
/// point at a route that does not exist. The resource's fields are read through
/// the path: `path.catalog_id`.
///
/// ```
#[doc = include_str!("doctest_resources.txt")]
/// // `Catalog` is at "/catalogs/{catalog_id}" in the root resource, which
/// // carries nothing, and `Item` at "/items/{item_id}" in `Catalog`.
/// let catalog = Catalog { catalog_id: 7, page: Some(2) }.path();
/// let item = catalog.to(Item { item_id: 3 });
///
/// // Each resource fills its own part; every other field is in the query string.
/// assert_eq!(item.to_string(), "/catalogs/7/items/3?page=2");
/// assert_eq!(item.item_id, 3);
/// assert_eq!(item.parent().catalog_id, 7);
/// ```
pub struct ResourcePath<R: Resource>(Arc<(R, Above<R>)>);

/// The path of a resource's parent: a [`ResourcePath`], or [`NoParent`] above
/// the root resource.
pub(crate) type Above<R> = <<R as Resource>::Parent as Chain>::ResourcePath;

impl<R: Resource> ResourcePath<R> {
    pub(crate) fn new(resource: R, parent: Above<R>) -> Self {
        Self(Arc::new((resource, parent)))
    }

    /// The path of `child` nested in this path's resource. Only a resource
    /// that names this one as its parent is taken:
    ///
    /// ```compile_fail,E0271
    #[doc = include_str!("doctest_resources.txt")]
    /// Document.path().to(Item { item_id: 3 });
    /// ```
    pub fn to<C>(&self, child: C) -> ResourcePath<C>
    where
        C: Resource<Parent = R>,
    {
        ResourcePath::new(child, self.clone())
    }

    /// The path of the resource this one is nested in. From it come its
    /// ancestors' fields, and the resources beside it:
    /// `at.parent().to(Sibling)`.
    pub fn parent(&self) -> &ResourcePath<R::Parent>
    where
        R::Parent: Resource + Parent<ResourcePath = ResourcePath<R::Parent>>,
    {
        &self.0.1
    }

    pub(crate) fn above(&self) -> &Above<R> {
        &self.0.1
    }

    /// The id of the outlet in this resource's view, which the view receives
    /// as [`Outlet::id`](crate::Outlet::id): the names of the resources from
    /// the root down to this one, as their types spell them. A root resource
    /// `Document` has `document-outlet`, a `Catalog` nested in it
    /// `document-catalog-outlet`, and a `CatalogItem` nested in the root
    /// `document-catalog_item-outlet`: a `_` joins the words of one name and a
    /// `-` joins the resources, so the outlets of one document never share an
    /// id.
    pub fn outlet(&self) -> String {
        outlet::<R>()
    }
}

pub(crate) fn outlet<R: Resource>() -> String {
    format!("{}-outlet", R::name())
}

/// A path is shared, not copied: resources need not be `Clone`.
impl<R: Resource> Clone for ResourcePath<R> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<R: Resource + Default> Default for ResourcePath<R>
where
    Above<R>: Default,
{
    fn default() -> Self {
        R::default().path()
    }
}

impl<R: Resource> Deref for ResourcePath<R> {
    type Target = R;

    fn deref(&self) -> &R {
        &self.0.0
    }
}

/// The URL: the parts of the path from the root resource down, each filled
/// from its own resource's fields, then every resource's other fields as the
/// one query string.
impl<R: Resource> Display for ResourcePath<R> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let (path, query) = self.print();
        formatter.write_str(&path)?;
        match query {
            query if query.is_empty() => Ok(()),
            query => write!(formatter, "?{query}"),
        }
    }
}

impl<R: Resource> ResourcePath<R> {
    /// The path and the query string this path prints as.
    fn print(&self) -> (String, String) {
        let mut path = R::route();
        let mut query = Serializer::new(String::new());
        R::print(self, &mut path, &mut query);
        assert!(
            !path.contains('{'),
            "{} has no field for a parameter of its path: {path}",
            type_name::<R>()
        );
        (path, query.finish())
    }
}

/// The parent of the root resource: none. It is not a resource.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NoParent;

/// What a resource names as its parent: a [`Resource`], or [`NoParent`].
/// Nothing else can be one, and naming anything else does not compile:
///
/// ```compile_fail,E0277
/// use htmx_rust::Resource;
/// use serde::{Deserialize, Serialize};
///
/// struct NotAResource;
///
/// #[derive(Serialize, Deserialize)]
/// struct Catalogs;
///
/// impl Resource for Catalogs {
///     type Parent = NotAResource;
/// }
/// ```
pub trait Parent: chain::Chain {}

impl Parent for NoParent {}

impl<R: Resource> Parent for R {}

/// Private, so that only this crate decides what a [`Parent`] is.
mod chain {
    use super::*;

    pub trait Chain {
        /// How many resources there are from the root down to this one.
        const DEPTH: usize;

        /// Where this resource stands: a [`ResourcePath`](super::ResourcePath),
        /// or nothing above the root resource.
        type ResourcePath: Clone + Send + Sync;

        /// The whole path as the router matches it, parameters in braces.
        fn route() -> String;

        /// The names of the resources from the root down to this one, as an
        /// id spells them: a `-` between resources and a `_` between the words
        /// of one resource's name, `document-catalog_item`.
        fn name() -> String;

        /// Checks this resource and its ancestors, whose fields' names are
        /// `seen`.
        fn check_at_startup(
            seen: &mut Vec<(&'static str, &'static str)>,
        ) -> Result<(), Misdeclared>;

        /// Reads this resource and its ancestors from what a URL carries.
        fn parse(fields: &str) -> Result<Self::ResourcePath, url::Error>;

        /// Fills this resource's parameters in the route, and its ancestors'
        /// before.
        fn print(at: &Self::ResourcePath, path: &mut String, query: &mut Serializer<'_, String>);
    }

    impl Chain for NoParent {
        const DEPTH: usize = 0;
        type ResourcePath = NoParent;

        fn route() -> String {
            String::new()
        }

        fn name() -> String {
            String::new()
        }

        fn check_at_startup(_: &mut Vec<(&'static str, &'static str)>) -> Result<(), Misdeclared> {
            Ok(())
        }

        fn parse(_: &str) -> Result<NoParent, url::Error> {
            Ok(NoParent)
        }

        fn print(_: &NoParent, _: &mut String, _: &mut Serializer<'_, String>) {}
    }

    fn name_without_module_or_generics<R>() -> &'static str {
        let without_generics = type_name::<R>().split('<').next().unwrap_or_default();
        without_generics.rsplit("::").next().unwrap_or_default()
    }

    fn snake_case(camel_case: &str) -> String {
        let mut snake_case = String::new();
        for (index, letter) in camel_case.char_indices() {
            if letter.is_uppercase() && index > 0 {
                snake_case.push('_');
            }
            snake_case.extend(letter.to_lowercase());
        }
        snake_case
    }

    impl<R: Resource> Chain for R {
        const DEPTH: usize = R::Parent::DEPTH + 1;
        type ResourcePath = ResourcePath<R>;

        fn route() -> String {
            let mut route = R::Parent::route();
            url::join(&mut route, R::PATH);
            route
        }

        fn name() -> String {
            let mut name = R::Parent::name();
            if !name.is_empty() {
                name.push('-');
            }
            name.push_str(&snake_case(name_without_module_or_generics::<R>()));
            name
        }

        fn check_at_startup(
            seen: &mut Vec<(&'static str, &'static str)>,
        ) -> Result<(), Misdeclared> {
            if R::Parent::DEPTH > 0 && Self::route() == R::Parent::route() {
                return Err(Misdeclared::NoPartOfThePath {
                    resource: type_name::<R>(),
                });
            }
            R::Parent::check_at_startup(seen)?;
            url::check_at_startup::<R>(R::PATH, seen)
        }

        fn parse(fields: &str) -> Result<ResourcePath<R>, url::Error> {
            Ok(ResourcePath::new(
                url::parse(fields)?,
                R::Parent::parse(fields)?,
            ))
        }

        fn print(at: &ResourcePath<R>, path: &mut String, query: &mut Serializer<'_, String>) {
            R::Parent::print(&at.0.1, path, query);
            url::print(&at.0.0, path, query);
        }
    }
}
