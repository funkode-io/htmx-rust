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

/// Why an app cannot start: a view is declared so that its URL cannot be
/// printed. Registering the view returns it, and nothing is served.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Misdeclared {
    /// A parameter of the view's path has no field to fill it.
    ParameterWithoutField {
        view: &'static str,
        path: String,
        parameter: String,
    },
}

impl Display for Misdeclared {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::ParameterWithoutField {
                view,
                path,
                parameter,
            } => write!(
                formatter,
                "{view} has no field for the parameter {{{parameter}}} of its path: {path}"
            ),
        }
    }
}

impl std::error::Error for Misdeclared {}

/// Checks that every parameter of `path` has a field of `T` to fill it, when a
/// view is registered. A type that does not name its fields
/// (`#[serde(flatten)]`) is not checked.
pub fn check_at_startup<T: DeserializeOwned>(path: &str) -> Result<(), Misdeclared> {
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
    let Some(names) = names else { return Ok(()) };
    let parameters = path.split('{').skip(1);
    for parameter in parameters.filter_map(|rest| Some(rest.split_once('}')?.0)) {
        if !names.contains(&parameter) {
            return Err(Misdeclared::ParameterWithoutField {
                view: type_name::<T>(),
                path: path.into(),
                parameter: parameter.into(),
            });
        }
    }
    Ok(())
}

/// Prints `path` with its parameters filled from the fields of `value` that
/// they name, then the other fields as the query string.
///
/// # Panics
///
/// If a parameter of the path has no field to fill it, or the value is not made
/// of named fields that each hold a plain value or a list of them.
pub fn print<T: Serialize>(path: &str, value: &T) -> String {
    let fields = serde_html_form::to_string(value)
        .unwrap_or_else(|error| panic!("{} does not print as a URL: {error}", type_name::<T>()));
    let mut path = path.to_owned();
    let mut query = Serializer::new(String::new());
    for (name, value) in form_urlencoded::parse(fields.as_bytes()) {
        let parameter = format!("{{{name}}}");
        if path.contains(&parameter) {
            // In a path a space is `%20`: a `+` there stands for itself.
            let value = byte_serialize(value.as_bytes()).collect::<String>();
            path = path.replace(&parameter, &value.replace('+', "%20"));
        } else {
            query.append_pair(&name, &value);
        }
    }
    assert!(
        !path.contains('{'),
        "{} has no field for a parameter of its path: {path}",
        type_name::<T>()
    );
    match query.finish() {
        query if query.is_empty() => path,
        query => format!("{path}?{query}"),
    }
}

/// Reads fields as `serde_html_form` does, and also into a type that has none
/// (`struct Home;`), whatever the URL carries.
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

    forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf option unit newtype_struct seq tuple tuple_struct map
        struct enum identifier ignored_any
    }
}
