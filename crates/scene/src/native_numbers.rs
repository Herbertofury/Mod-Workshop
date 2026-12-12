//! Desktop dependencies may enable serde_json's arbitrary_precision feature.
//! A tagged enum buffers its fields with deserialize_any. In that mode a decimal
//! can arrive as a private number map rather than a float. Normalize the JSON
//! on that failure only. Preserve duplicate-field errors before converting to
//! Value, whose map representation otherwise keeps only the final occurrence.
use super::Command;
use serde::de::{Deserialize, Deserializer, Error, MapAccess, SeqAccess, Visitor};
use serde_json::{Number, Value};
use std::collections::BTreeSet;
use std::fmt;

struct Unique;
impl<'de> Deserialize<'de> for Unique {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_any(Unique)
    }
}
impl<'de> Visitor<'de> for Unique {
    type Value = Unique;
    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("unique keys in a scene command")
    }
    fn visit_unit<E>(self) -> Result<Self, E> {
        Ok(self)
    }
    fn visit_bool<E>(self, _: bool) -> Result<Self, E> {
        Ok(self)
    }
    fn visit_str<E>(self, _: &str) -> Result<Self, E> {
        Ok(self)
    }
    fn visit_u64<E>(self, _: u64) -> Result<Self, E> {
        Ok(self)
    }
    fn visit_i64<E>(self, _: i64) -> Result<Self, E> {
        Ok(self)
    }
    fn visit_f64<E>(self, _: f64) -> Result<Self, E> {
        Ok(self)
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self, A::Error> {
        while seq.next_element::<Unique>()?.is_some() {}
        Ok(self)
    }
    fn visit_map<A: MapAccess<'de>>(self, mut fields: A) -> Result<Self, A::Error> {
        let mut seen = BTreeSet::new();
        while let Some(key) = fields.next_key::<String>()? {
            if !seen.insert(key) {
                return Err(A::Error::custom("duplicate field in scene command"));
            }
            fields.next_value::<Unique>()?;
        }
        Ok(self)
    }
}

fn normalize(value: &mut Value) -> super::Result<()> {
    match value {
        Value::Object(fields) => fields.values_mut().try_for_each(normalize),
        Value::Array(items) => items.iter_mut().try_for_each(normalize),
        Value::Number(n) if !n.is_i64() && !n.is_u64() => {
            *n = n
                .as_f64()
                .and_then(Number::from_f64)
                .ok_or("Nonfinite scene number")?;
            Ok(())
        }
        _ => Ok(()),
    }
}

impl Command {
    /// Parse a single operation or a batch, with native decimal support.
    pub fn batch(raw: &str) -> super::Result<Vec<Command>> {
        let parsed = if raw.trim_start().starts_with('[') {
            serde_json::from_str(raw)
        } else {
            serde_json::from_str(raw).map(|command| vec![command])
        };
        parsed.or_else(|error| recover(raw, error))
    }
}

fn recover(raw: &str, error: serde_json::Error) -> super::Result<Vec<Command>> {
    if !error.is_data() {
        return Err(error.to_string());
    }
    serde_json::from_str::<Unique>(raw).map_err(|e| e.to_string())?;
    let mut value: Value = serde_json::from_str(raw).map_err(|e| e.to_string())?;
    normalize(&mut value)?;
    match value {
        Value::Array(_) => serde_json::from_value(value),
        _ => serde_json::from_value(value).map(|item| vec![item]),
    }
    .map_err(|_| error.to_string())
}
