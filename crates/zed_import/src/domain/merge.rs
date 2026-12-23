use serde_json::{Map, Value};

/// Objects with one of these keys describe a single choice: mixing the fields of two of
/// them would produce a combination that neither editor had.
const SINGLE_CHOICE_KEYS: &[&str] = &["provider", "mode", "command", "source", "url"];

/// Adds to `existing` what only `imported` has. Existing values always win.
pub fn merge_missing(existing: &mut Value, imported: &Value) {
    let (Value::Object(existing), Value::Object(imported)) = (existing, imported) else {
        return;
    };
    if is_single_choice(existing) || is_single_choice(imported) {
        return;
    }
    for (key, value) in imported {
        match existing.get_mut(key) {
            Some(current) => merge_missing(current, value),
            None => {
                existing.insert(key.clone(), value.clone());
            }
        }
    }
}

fn is_single_choice(object: &Map<String, Value>) -> bool {
    SINGLE_CHOICE_KEYS
        .iter()
        .any(|key| object.get(*key).is_some_and(|value| !value.is_object()))
}

/// Entries of `imported` that `existing` lacks. Tasks and debug configurations are the
/// same entry when they share the label, even if the rest was edited.
pub fn missing_entries(existing: &[Value], imported: &[Value]) -> Vec<Value> {
    imported
        .iter()
        .filter(|entry| {
            !existing.iter().any(|current| {
                current == *entry
                    || (entry.get("label").is_some() && entry.get("label") == current.get("label"))
            })
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn existing_values_win_and_missing_ones_are_added() {
        let mut existing = json!({"tab_size": 2, "terminal": {"font_size": 12}});
        let imported = json!({"tab_size": 8, "vim_mode": true, "terminal": {"font_size": 20, "blinking": "on"}});
        merge_missing(&mut existing, &imported);
        assert_eq!(
            existing,
            json!({"tab_size": 2, "vim_mode": true, "terminal": {"font_size": 12, "blinking": "on"}})
        );
    }

    #[test]
    fn single_choices_are_not_mixed() {
        let mut existing = json!({"default_model": {"provider": "openai", "model": "a"}});
        let before = existing.clone();
        let imported =
            json!({"default_model": {"provider": "anthropic", "model": "b", "effort": "high"}});
        merge_missing(&mut existing, &imported);
        assert_eq!(existing, before);
    }

    #[test]
    fn entries_match_by_value_or_label() {
        let existing = [
            json!({"label": "test", "command": "a"}),
            json!({"bindings": {}}),
        ];
        let imported = [
            json!({"label": "test", "command": "b"}),
            json!({"bindings": {}}),
            json!({"label": "run"}),
        ];
        assert_eq!(
            missing_entries(&existing, &imported),
            vec![json!({"label": "run"})]
        );
    }
}
