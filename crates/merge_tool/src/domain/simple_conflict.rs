use std::{iter, ops::Range};

use imara_diff::{Algorithm, Diff, InternedInput};

/// Merges two versions of the same rows when they changed different words, which is what makes a
/// conflict simple. Returns `None` when the changes overlap or touch: there only the user knows.
pub fn merge_words(base: &str, left: &str, right: &str) -> Option<String> {
    let base_tokens = tokens(base);
    let mut changes = changes(&base_tokens, left);
    for change in self::changes(&base_tokens, right) {
        if !changes.contains(&change) {
            changes.push(change);
        }
    }
    changes.sort_by_key(|change| (change.base.start, change.base.end));

    let mut merged = String::new();
    let mut position = 0;
    for (index, change) in changes.iter().enumerate() {
        if index > 0 && change.base.start <= position {
            return None;
        }
        merged.extend(
            base_tokens
                .get(position..change.base.start)?
                .iter()
                .copied(),
        );
        merged.push_str(&change.text);
        position = change.base.end;
    }
    merged.extend(base_tokens.get(position..)?.iter().copied());
    Some(merged)
}

#[derive(PartialEq, Eq)]
struct WordChange {
    base: Range<usize>,
    text: String,
}

fn changes(base: &[&str], other: &str) -> Vec<WordChange> {
    let other = tokens(other);
    let mut input: InternedInput<&str> = InternedInput::default();
    input.update_before(base.iter().copied());
    input.update_after(other.iter().copied());
    Diff::compute(Algorithm::Myers, &input)
        .hunks()
        .map(|hunk| WordChange {
            base: hunk.before.start as usize..hunk.before.end as usize,
            text: other
                .get(hunk.after.start as usize..hunk.after.end as usize)
                .unwrap_or_default()
                .concat(),
        })
        .collect()
}

/// Whole words, and every other character on its own.
fn tokens(text: &str) -> Vec<&str> {
    let is_word = |character: char| character.is_alphanumeric() || character == '_';
    let mut rest = text;
    iter::from_fn(|| {
        let first = rest.chars().next()?;
        let end = if is_word(first) {
            rest.find(|character| !is_word(character))
                .unwrap_or(rest.len())
        } else {
            first.len_utf8()
        };
        let (token, after) = rest.split_at(end);
        rest = after;
        Some(token)
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_changes_to_different_words() {
        assert_eq!(
            merge_words(
                "final int pages = 10;",
                "final int pages = 20;",
                "final long pages = 10;"
            )
            .as_deref(),
            Some("final long pages = 20;")
        );
        assert_eq!(
            merge_words("one();\ntwo(a);", "uno();\ntwo(a);", "one();\ntwo(b);").as_deref(),
            Some("uno();\ntwo(b);")
        );
    }

    #[test]
    fn a_change_made_by_both_is_taken_once() {
        assert_eq!(
            merge_words("è a + b", "è x + b", "è x + c").as_deref(),
            Some("è x + c")
        );
    }

    #[test]
    fn leaves_real_conflicts_to_the_user() {
        assert_eq!(merge_words("size = 1", "size = 2", "size = 3"), None);
        assert_eq!(merge_words("f(a)", "f(a, b)", "f(a, c)"), None);
        assert_eq!(merge_words("", "left", "right"), None);
        assert_eq!(merge_words("a b", "", "a c"), None);
    }
}
