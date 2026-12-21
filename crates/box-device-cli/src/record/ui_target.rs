//! Serializable UI target identity used to re-resolve pointer actions.

use serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UiTarget {
    pub id: String,
    pub text: String,
    pub desc: String,
    pub bounds: [i32; 4],
}

impl UiTarget {
    pub(crate) fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "text": self.text,
            "desc": self.desc,
            "bounds": self.bounds,
        })
    }

    pub(crate) fn from_json(value: &Value) -> Option<Self> {
        let bounds = value.get("bounds")?.as_array()?;
        if bounds.len() != 4 {
            return None;
        }
        let mut parsed = [0i32; 4];
        for (slot, raw) in parsed.iter_mut().zip(bounds) {
            *slot = raw.as_i64()?.try_into().ok()?;
        }
        Some(Self {
            id: value.get("id").and_then(Value::as_str).unwrap_or_default().to_owned(),
            text: value.get("text").and_then(Value::as_str).unwrap_or_default().to_owned(),
            desc: value.get("desc").and_then(Value::as_str).unwrap_or_default().to_owned(),
            bounds: parsed,
        })
    }

    /// Short human label used by `box-adb record show`.
    pub fn label(&self) -> String {
        if !self.id.is_empty() {
            return format!("id={}", self.id);
        }
        if !self.desc.is_empty() {
            return format!("desc={:?}", self.desc);
        }
        if !self.text.is_empty() {
            return format!("text={:?}", self.text);
        }
        "-".to_owned()
    }
}
