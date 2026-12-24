//! Keep the exact number spelling and reject duplicate keys before decoding fields.

use super::error::{Code, Result};
use serde::de::{DeserializeOwned, Deserializer, MapAccess, Visitor};
use serde_json::value::RawValue;
use std::{collections::BTreeMap, fmt, ops::RangeInclusive};

pub(super) struct Fields<'a>(BTreeMap<String, &'a RawValue>);

struct Object;

impl<'de> Visitor<'de> for Object {
    type Value = Fields<'de>;

    fn expecting(&self, out: &mut fmt::Formatter) -> fmt::Result {
        out.write_str("one JSON object")
    }

    fn visit_map<M: MapAccess<'de>>(
        self,
        mut map: M,
    ) -> std::result::Result<Self::Value, M::Error> {
        let mut fields = BTreeMap::new();
        while let Some(key) = map.next_key::<String>()? {
            if fields.contains_key(&key) {
                return Err(serde::de::Error::custom(format!("Repeated field {key}")));
            }
            fields.insert(key, map.next_value()?);
        }
        Ok(Fields(fields))
    }
}

impl<'a> Fields<'a> {
    pub fn parse(data: &'a [u8]) -> serde_json::Result<Self> {
        let mut decoder = serde_json::Deserializer::from_slice(data);
        let fields = decoder.deserialize_map(Object)?;
        decoder.end()?;
        Ok(fields)
    }

    pub fn raw(&mut self, field: &str) -> Option<&'a str> {
        self.0.remove(field).map(RawValue::get)
    }

    pub fn take<T: DeserializeOwned>(&mut self, field: &str) -> Result<Option<T>> {
        self.raw(field)
            .map(|raw| {
                serde_json::from_str(raw).map_err(|error| {
                    Code::InvalidRequest.error(
                        field,
                        error.to_string(),
                        "Use the declared JSON type and value.",
                    )
                })
            })
            .transpose()
    }

    pub fn text(&mut self, field: &str, default: &str) -> Result<String> {
        let value = self
            .take::<String>(field)?
            .unwrap_or_else(|| default.to_owned());
        if ["\0", "<|", "<think>", "</think>"]
            .iter()
            .any(|marker| value.contains(marker))
        {
            return Err(Code::InvalidRequest.error(
                field,
                "Invalid control marker.",
                "Remove NUL and model control markers from the text.",
            ));
        }
        Ok(value.replace("\r\n", "\n").replace('\r', "\n"))
    }

    /// Read the JSON integer spelling directly so -0 stays an integer and -0.0 does not.
    pub fn integer(
        &mut self,
        field: &str,
        default: u32,
        range: RangeInclusive<u32>,
    ) -> Result<u32> {
        let Some(raw) = self.raw(field) else {
            return Ok(default);
        };
        raw.parse::<i64>()
            .ok()
            .and_then(|n| u32::try_from(n).ok())
            .filter(|n| range.contains(n))
            .ok_or_else(|| {
                Code::InvalidRequest.error(
                    field,
                    format!(
                        "{field} must be an integer from {} to {}.",
                        range.start(),
                        range.end()
                    ),
                    "Use an integer without a decimal point or exponent.",
                )
            })
    }

    pub fn finish(self) -> Result<()> {
        if let Some(field) = self.0.keys().next() {
            return Err(Code::InvalidRequest.error(
                field.as_str(),
                "Unknown request field.",
                "Use only the text fields listed by describe.",
            ));
        }
        Ok(())
    }
}
