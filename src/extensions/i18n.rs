//! Snapshot the packaged default catalogue. No locale can introduce a
//! filesystem path outside the installation or change host permissions.
use serde_json::Value;

pub(super) fn load(
    locale: Option<&str>,
    load: &mut impl FnMut(&str, &str) -> Result<String, String>,
) -> Result<Value, String> {
    let Some(locale) = locale else {
        return Ok(Value::Null);
    };
    if locale.is_empty()
        || locale.len() > 35
        || !locale
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
    {
        return Err("Invalid default locale.".into());
    }
    let source = load(&format!("_locales/{locale}/messages.json"), ".json")?;
    let messages: serde_json::Map<String, Value> =
        serde_json::from_str(&source).map_err(|_| "Invalid extension message catalogue.")?;
    Ok(Value::Object(
        messages
            .into_iter()
            .map(|(key, value)| (key.to_ascii_lowercase(), value))
            .collect(),
    ))
}

pub(super) fn expand(name: &str, catalogue: &Value) -> Result<String, String> {
    if let Some(key) = name
        .strip_prefix("__MSG_")
        .and_then(|k| k.strip_suffix("__"))
    {
        return catalogue[key.to_ascii_lowercase()]["message"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| "Missing translation for the extension name.".into());
    }
    Ok(name.into())
}
