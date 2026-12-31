//! Treat the DOM snapshot and the sandbox's edits as two independent,
//! untrusted inputs. Only the browser maps indices back to live elements.
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use url::Url;

#[derive(Deserialize)]
struct Node {
    parent: i32,
    slot: u16,
    tag: String,
    attrs: BTreeMap<String, String>,
}

#[derive(Debug)]
pub(super) struct Target {
    tag: String,
    id: String,
    path: Vec<u16>,
}

fn allowed(tag: &str) -> bool {
    !tag.is_empty()
        && tag.len() <= 64
        && tag
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        && !matches!(
            tag,
            "script"
                | "style"
                | "template"
                | "noscript"
                | "iframe"
                | "object"
                | "embed"
                | "input"
                | "textarea"
                | "select"
                | "option"
                | "link"
                | "meta"
                | "base"
                | "html"
                | "svg"
                | "math"
        )
}

pub(super) fn capture(raw: &str) -> Option<(Vec<Target>, Value)> {
    if raw.len() > 384 * 1024 {
        return None;
    }
    let nodes: Value = serde_json::from_str(raw).ok()?;
    let rows = nodes.as_array()?;
    if rows.is_empty() || rows.len() > 1800 {
        return None;
    }
    let mut targets: Vec<Target> = Vec::with_capacity(rows.len());
    for (index, row) in rows.iter().enumerate() {
        let Node {
            tag,
            parent,
            slot,
            mut attrs,
        } = serde_json::from_value(row.clone()).ok()?;
        if !allowed(&tag) || !row["text"].is_string() {
            return None;
        }
        let mut path = Vec::new();
        if index == 0 {
            if tag != "body" || parent != -1 {
                return None;
            }
        } else {
            let parent = targets.get(usize::try_from(parent).ok()?)?;
            if parent.path.len() >= 40 || slot >= 4096 {
                return None;
            }
            path.clone_from(&parent.path);
            path.push(slot);
        }
        let id = attrs.remove("id").unwrap_or_default();
        targets.push(Target { tag, id, path });
    }
    Some((targets, nodes))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Edit {
    index: i32,
    key: String,
    value: String,
}

fn valid(key: &str, value: &str) -> bool {
    if value.len() > 2048 || value.contains('\0') {
        return false;
    }
    match key {
        "$hidden" => matches!(value, "1" | "0"),
        "$remove" => value == "1",
        "$class" | "$text" => true,
        _ => {
            key.len() <= 40
                && key.bytes().all(|b| b.is_ascii_lowercase() || b == b'-')
                && !value.contains([';', ':', '{', '}'])
                && super::super::css::validate(&format!(
                    "x{{{key}:{}}}",
                    if value.is_empty() { "initial" } else { value }
                ))
                .is_ok()
        },
    }
}

pub(super) fn script(url: &Url, targets: &[Target], edits: Vec<Value>) -> Option<String> {
    let mut patch = Vec::new();
    for edit in edits.into_iter().take(256) {
        let Ok(Edit { index, key, value }) = serde_json::from_value(edit) else {
            continue;
        };
        if !valid(&key, &value) {
            continue;
        }
        if index == -1 && key == "$class" {
            patch.push(json!({"tag":"html","id":"","path":[],"key":key,"value":value}));
        } else if let Some(t) = targets.get(index as usize) {
            patch.push(json!({"tag":t.tag,"id":t.id,"path":t.path,"key":key,"value":value}));
        }
    }
    (!patch.is_empty()).then(|| {
        format!(
            "{}({},{})",
            include_str!("apply.js"),
            json!(url.as_str()),
            Value::Array(patch)
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_known_inert_operations_reach_the_frame() {
        let raw = r#"[{"slot":0,"parent":-1,"tag":"body","attrs":{},"text":""},{"slot":5,"parent":0,"tag":"div","attrs":{"id":"comments"},"text":"Hi"}]"#;
        let (targets, _) = capture(raw).unwrap();
        assert_eq!(targets[1].path, [5]);
        for invalid in [
            raw.replace("div", "script"),
            raw.replace("div", "style"),
            raw.replace("div", "input"),
            raw.replace("\"parent\":0", "\"parent\":1"),
        ] {
            assert!(capture(&invalid).is_none());
        }
        let url = Url::parse("https://example.org/").unwrap();
        for (key, value) in [
            ("background-image", "url(a)"),
            ("onclick", "alert()"),
            ("display", "none;color:red"),
            ("color", "var(--x)"),
            ("src", "a"),
        ] {
            assert!(
                script(
                    &url,
                    &targets,
                    vec![json!({"index":1,"key":key,"value":value})]
                )
                .is_none()
            );
        }
        assert!(
            script(
                &url,
                &targets,
                vec![json!({"index":2,"key":"display","value":"none"})]
            )
            .is_none()
        );
        assert!(
            script(
                &url,
                &targets,
                vec![json!({"index":1,"key":"display","value":"none"})]
            )
            .is_some()
        );
    }
}
