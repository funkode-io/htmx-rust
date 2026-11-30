//! A value's fields, read from a URL and printed back as one. The two are
//! inverse: what is printed here is parsed here.

use std::{
    any::type_name,
    fmt::{self, Display, Formatter},
};

use axum::extract::RawPathParams;
use form_urlencoded::{Serializer, byte_serialize};
use serde::{
    Serialize,
    de::{DeserializeOwned, Deserializer, Error as _, Visitor, value},
    forward_to_deserialize_any,
};

pub use serde_html_form::de::Error;

/// What a request's URL carries, as one list of fields: the path parameters,
/// then the query string.
pub fn fields(parameters: &RawPathParams, query: Option<&str>) -> String {
    let parameters = Serializer::new(String::new())
        .extend_pairs(parameters)
        .finish();
    format!("{parameters}&{}", query.unwrap_or_default())
}

pub fn parse<T: DeserializeOwned>(fields: &str) -> Result<T, Error> {
    T::deserialize(Fields(serde_html_form::Deserializer::new(
        form_urlencoded::parse(fields.as_bytes()),
    )))
}

/// Why an app cannot start: a resource is declared so that its URL cannot be
/// read or printed. Registering the resource returns it, and nothing is served.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Misdeclared {
    /// The resource is not a struct with named fields, or none; or one of its
    /// fields is flattened.
    FieldsNotNamed { resource: &'static str },
    /// A parameter of the resource's part of the path has no field to fill it.
    ParameterWithoutField {
        resource: &'static str,
        parameter: String,
    },
    /// A resource and one it is nested in have a field of the same name, and
    /// both are read from the same fields of the URL.
    FieldNamedTwice {
        resource: &'static str,
        ancestor: &'static str,
        field: &'static str,
    },
    /// A resource nested in another adds no part to the path, so its address
    /// would be its parent's.
    NoPartOfThePath { resource: &'static str },
}

impl Display for Misdeclared {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::FieldsNotNamed { resource } => write!(
                formatter,
                "{resource} does not name its fields: a resource is a struct with named fields, \
                 or none, and none of them flattened"
            ),
            Self::ParameterWithoutField {
                resource,
                parameter,
            } => write!(
                formatter,
                "{resource} has no field for the parameter {{{parameter}}} of its part of the path"
            ),
            Self::FieldNamedTwice {
                resource,
                ancestor,
                field,
            } => write!(
                formatter,
                "{resource} and {ancestor}, which it is nested in, both have a field named \
                 {field}: a name is used once on the way down"
            ),
            Self::NoPartOfThePath { resource } => write!(
                formatter,
                "{resource} has no part of the path: a resource nested in another adds its own \
                 part, so that its address is its own"
            ),
        }
    }
}

impl std::error::Error for Misdeclared {}

/// The names of the fields `T` asks for, when it is a struct that names them.
fn field_names<T: DeserializeOwned>() -> Option<&'static [&'static str]> {
    /// Takes the names of the fields a type asks for, and nothing else.
    struct Names<'a>(&'a mut Option<&'static [&'static str]>);

    impl<'de> Deserializer<'de> for Names<'_> {
        type Error = value::Error;

        fn deserialize_any<V: Visitor<'de>>(self, _: V) -> Result<V::Value, value::Error> {
            Err(value::Error::custom(""))
        }

        fn deserialize_unit_struct<V: Visitor<'de>>(
            self,
            name: &'static str,
            visitor: V,
        ) -> Result<V::Value, value::Error> {
            self.deserialize_struct(name, &[], visitor)
        }

        fn deserialize_struct<V: Visitor<'de>>(
            self,
            _: &'static str,
            fields: &'static [&'static str],
            _: V,
        ) -> Result<V::Value, value::Error> {
            *self.0 = Some(fields);
            Err(value::Error::custom(""))
        }

        forward_to_deserialize_any! {
            bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
            bytes byte_buf option unit newtype_struct seq tuple tuple_struct map
            enum identifier ignored_any
        }
    }

    let mut names = None;
    let _ = T::deserialize(Names(&mut names));
    names
}

/// Checks one resource of a chain when it is registered: that every parameter
/// of its `part` of the path has a field of `T` to fill it, and that none of
/// its fields has the name of a field `seen` in an ancestor, since every
/// resource on a chain is read from the same fields of the URL.
pub fn check_at_startup<T: DeserializeOwned>(
    part: &str,
    seen: &mut Vec<(&'static str, &'static str)>,
) -> Result<(), Misdeclared> {
    let resource = type_name::<T>();
    let names = field_names::<T>().ok_or(Misdeclared::FieldsNotNamed { resource })?;
    let parameters = part.split('{').skip(1);
    for parameter in parameters.filter_map(|rest| Some(rest.split_once('}')?.0)) {
        if !names.contains(&parameter) {
            return Err(Misdeclared::ParameterWithoutField {
                resource,
                parameter: parameter.into(),
            });
        }
    }
    for &field in names {
        if let Some(&(_, ancestor)) = seen.iter().find(|(seen, _)| *seen == field) {
            return Err(Misdeclared::FieldNamedTwice {
                resource,
                ancestor,
                field,
            });
        }
        seen.push((field, resource));
    }
    Ok(())
}

/// Adds a resource's `part` to the `path` of its ancestors. A last `/` gives way to
/// a part that starts with one, and a path that is still empty is `/`.
pub fn join(path: &mut String, part: &str) {
    if part.starts_with('/') && path.ends_with('/') {
        path.pop();
    }
    path.push_str(part);
    if path.is_empty() {
        path.push('/');
    }
}

/// Prints one resource of a chain into the `path` of its chain, which starts as
/// the route the router matches: fills the parameters that the fields of
/// `value` name, and adds its other fields to `query`. So the path printed is
/// the route with its parameters filled, whatever the values.
///
/// # Panics
///
/// If the value is not made of named fields that each hold a plain value or a
/// list of them.
pub fn print<T: Serialize>(value: &T, path: &mut String, query: &mut Serializer<'_, String>) {
    let fields = serde_html_form::to_string(value)
        .unwrap_or_else(|error| panic!("{} does not print as a URL: {error}", type_name::<T>()));
    for (name, value) in form_urlencoded::parse(fields.as_bytes()) {
        let parameter = format!("{{{name}}}");
        if path.contains(&parameter) {
            // In a path a space is `%20`: a `+` there stands for itself.
            let value = byte_serialize(value.as_bytes()).collect::<String>();
            *path = path.replace(&parameter, &value.replace('+', "%20"));
        } else {
            query.append_pair(&name, &value);
        }
    }
}

/// Reads fields as `serde_html_form` does, and also into a type that has none
/// (`struct Home;`, or `()`), whatever the URL carries.
struct Fields<'de>(serde_html_form::Deserializer<'de>);

impl<'de> Deserializer<'de> for Fields<'de> {
    type Error = Error;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        self.0.deserialize_any(visitor)
    }

    fn deserialize_unit_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        visitor: V,
    ) -> Result<V::Value, Error> {
        visitor.visit_unit()
    }

    fn deserialize_unit<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_unit()
    }

    forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf option newtype_struct seq tuple tuple_struct map
        struct enum identifier ignored_any
    }
}
