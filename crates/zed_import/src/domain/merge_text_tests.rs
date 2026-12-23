use super::*;
use pretty_assertions::assert_eq;
use serde_json::json;

const PRISTINE: &str = "// template\n{\"ui_font_size\": 16}";

fn merged(existing: Option<&str>, imported: &str) -> String {
    merge_json_text(existing, imported, PRISTINE).unwrap().text
}

fn parse(text: &str) -> Value {
    parse_json_with_comments(text).unwrap()
}

#[test]
fn copies_verbatim_when_nothing_was_chosen_yet() {
    let zed = "{\n  // my comment\n  \"tab_size\": 3,\n}";
    for existing in [
        None,
        Some(""),
        Some("// only a comment"),
        Some("{}"),
        Some(PRISTINE),
    ] {
        assert_eq!(merged(existing, zed), zed);
    }
}

#[test]
fn keeps_comments_of_both_kinds_of_files() {
    let zed = "{\n  // mine\n  \"tab_size\": 3,\n  \"server_url\": \"https://zed.dev\"\n}";
    let copied = merged(None, zed);
    assert!(copied.contains("// mine"));
    assert_eq!(parse(&copied), json!({"tab_size": 3}));

    let existing = "{\n  // chosen here\n  \"tab_size\": 2\n}";
    let result = merged(Some(existing), "{\"tab_size\": 3, \"vim_mode\": true}");
    assert!(result.contains("// chosen here"));
    assert_eq!(parse(&result), json!({"tab_size": 2, "vim_mode": true}));
}

#[test]
fn existing_bindings_stay_last() {
    let existing = "[\n  // here\n  {\"bindings\": {\"a\": \"x\"}}\n]";
    let zed = "[{\"bindings\": {\"a\": \"y\"}}]";
    let result = merged(Some(existing), zed);
    assert!(result.contains("// here"));
    assert_eq!(
        parse(&result),
        json!([{"bindings": {"a": "y"}}, {"bindings": {"a": "x"}}])
    );
    assert_eq!(merged(Some(&result), zed), result);
}

#[test]
fn invalid_files_are_errors() {
    assert!(merge_json_text(Some("{ nope"), "{\"a\": 1}", PRISTINE).is_err());
    assert!(merge_json_text(None, "{ nope", PRISTINE).is_err());
}

#[test]
fn instructions_are_appended_once() {
    let first = merge_plain_text(Some("Be brief."), "Use tabs.\n");
    assert_eq!(first, "Be brief.\n\nUse tabs.\n");
    assert_eq!(merge_plain_text(Some(&first), "Use tabs.\n"), first);
    assert_eq!(merge_plain_text(None, "Use tabs.\n"), "Use tabs.\n");
}
