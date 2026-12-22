use std::{fmt, marker::PhantomData};

use serde::{
    Deserialize, Deserializer,
    de::{MapAccess, Visitor, value::MapAccessDeserializer},
};

pub(crate) const MAX_REJECTION_RESPONSE_BYTES: usize = 1024;

// Vaultwarden 1.37.5 (6ed6921c), password_login and ApiErrorResponse.
// It sends three copies of this message and empty OAuth error fields.
const CREDENTIAL_REJECTION: &str = "Username or password is incorrect. Try again";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Rejection<'a> {
    message: &'a str,
    #[serde(borrow, deserialize_with = "object")]
    validation_errors: ValidationErrors<'a>,
    #[serde(borrow, deserialize_with = "object")]
    error_model: ErrorModel<'a>,
    error: &'a str,
    #[serde(rename = "error_description")]
    error_description: &'a str,
    #[serde(rename = "exceptionMessage")]
    _exception_message: (),
    #[serde(rename = "exceptionStackTrace")]
    _exception_stack_trace: (),
    #[serde(rename = "innerExceptionMessage")]
    _inner_exception_message: (),
    object: &'a str,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ValidationErrors<'a> {
    #[serde(rename = "", borrow)]
    messages: [&'a str; 1],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ErrorModel<'a> {
    message: &'a str,
    object: &'a str,
}

pub(super) fn is_invalid_credentials(bytes: &[u8]) -> bool {
    let mut json = serde_json::Deserializer::from_slice(bytes);
    let Ok(rejection) = object::<_, Rejection<'_>>(&mut json) else {
        return false;
    };
    json.end().is_ok()
        && rejection.message == CREDENTIAL_REJECTION
        && rejection.validation_errors.messages == [CREDENTIAL_REJECTION]
        && rejection.error_model.message == CREDENTIAL_REJECTION
        && rejection.error_model.object == "error"
        && rejection.object == "error"
        && rejection.error.is_empty()
        && rejection.error_description.is_empty()
}

// Serde structs can also decode positional sequences. Require JSON objects
// at all three levels and let the typed fields reject duplicates and extras.
fn object<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    struct Object<T>(PhantomData<T>);
    impl<'de, T: Deserialize<'de>> Visitor<'de> for Object<T> {
        type Value = T;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("a fixture error object")
        }

        fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<T, A::Error> {
            T::deserialize(MapAccessDeserializer::new(map))
        }
    }
    deserializer.deserialize_map(Object(PhantomData))
}
