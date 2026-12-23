use anyhow::{Context as _, Result};
use serde_json::Value;
use settings_json::{
    find_value_range_in_json_text, infer_json_indent_size, parse_json_with_comments,
    to_pretty_json, update_value_in_json_text,
};

use super::{
    merge::{merge_missing, missing_entries},
    scrub::{remove_secrets, remove_zed_services},
};

pub struct MergedText {
    pub text: String,
    pub secrets_left_out: usize,
}

/// Merges two JSON files with comments, keeping the comments of the existing one.
///
/// `pristine` is the file Asteriden creates by itself: an existing file equal to it holds
/// no user choice, so the imported one replaces it.
pub fn merge_json_text(
    existing: Option<&str>,
    imported: &str,
    pristine: &str,
) -> Result<MergedText> {
    let original: Value =
        parse_json_with_comments(imported).context("Zed's file is not valid JSON")?;
    let mut cleaned = original.clone();
    remove_zed_services(&mut cleaned);
    let secrets_left_out = remove_secrets(&mut cleaned);

    let text = match existing.filter(|text| !is_blank(text)) {
        None => replace(imported, &original, &cleaned),
        Some(existing) => {
            let current: Value = parse_json_with_comments(existing)
                .context("Asteriden's file is not valid JSON, fix it and import again")?;
            let pristine: Option<Value> = parse_json_with_comments(pristine).ok();
            if is_empty(&current) || Some(&current) == pristine.as_ref() {
                replace(imported, &original, &cleaned)
            } else {
                merge_into(existing, &current, &cleaned)?
            }
        }
    };
    Ok(MergedText {
        text,
        secrets_left_out,
    })
}

/// Appends the imported instructions, unless they are already there.
pub fn merge_plain_text(existing: Option<&str>, imported: &str) -> String {
    match existing.filter(|text| !text.trim().is_empty()) {
        None => imported.to_owned(),
        Some(existing) if existing.contains(imported.trim()) => existing.to_owned(),
        Some(existing) => format!("{}\n\n{}\n", existing.trim_end(), imported.trim()),
    }
}

fn merge_into(text: &str, current: &Value, imported: &Value) -> Result<String> {
    match (current, imported) {
        (Value::Object(_), Value::Object(_)) => {
            let mut merged = current.clone();
            merge_missing(&mut merged, imported);
            Ok(replace(text, current, &merged))
        }
        (Value::Array(current), Value::Array(imported)) => prepend(
            text,
            current.is_empty(),
            &missing_entries(current, imported),
        ),
        _ => anyhow::bail!("The two files have a different structure"),
    }
}

/// The last binding wins in a keymap: imported entries go first so existing ones prevail.
fn prepend(text: &str, is_empty: bool, entries: &[Value]) -> Result<String> {
    if entries.is_empty() {
        return Ok(text.to_owned());
    }
    let range = find_value_range_in_json_text::<&str>(text, &[]).context("No list in the file")?;
    let entries = entries
        .iter()
        .map(|entry| format!("\n  {}", to_pretty_json(entry, 2, 2)))
        .collect::<Vec<_>>()
        .join(",");
    let separator = if is_empty { "\n" } else { "," };
    let mut text = text.to_owned();
    text.insert_str(range.start + 1, &format!("{entries}{separator}"));
    Ok(text)
}

fn replace(text: &str, old: &Value, new: &Value) -> String {
    let mut text = text.to_owned();
    if old != new {
        let indent = infer_json_indent_size(&text);
        update_value_in_json_text(
            &mut text,
            &mut Vec::new(),
            indent,
            old,
            new,
            &mut Vec::new(),
        );
        // The in-place edit is best effort: a wrong result could keep a secret or lose a value.
        if parse_json_with_comments::<Value>(&text).ok().as_ref() != Some(new) {
            text = to_pretty_json(new, 2, 0);
        }
    }
    text
}

fn is_blank(text: &str) -> bool {
    text.lines()
        .map(str::trim)
        .all(|line| line.is_empty() || line.starts_with("//"))
}

fn is_empty(value: &Value) -> bool {
    match value {
        Value::Object(object) => object.is_empty(),
        Value::Array(array) => array.is_empty(),
        Value::Null => true,
        _ => false,
    }
}

#[cfg(test)]
#[path = "merge_text_tests.rs"]
mod tests;
