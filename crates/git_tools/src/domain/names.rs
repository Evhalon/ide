/// Says why Git would refuse `name` for a tag or a remote, following `git check-ref-format`.
pub fn name_error(name: &str) -> Option<&'static str> {
    if name.is_empty() {
        return Some("Enter a name.");
    }
    if name.starts_with('-') {
        return Some("The name can't start with a dash.");
    }
    if name
        .chars()
        .any(|character| character.is_whitespace() || character.is_control())
    {
        return Some("The name can't contain spaces.");
    }
    if name.contains(['~', '^', ':', '?', '*', '[', '\\']) {
        return Some("The name can't contain ~ ^ : ? * [ or \\.");
    }
    if name.contains("..") || name.contains("@{") || name == "@" {
        return Some("The name can't contain \"..\" or \"@{\", or be just \"@\".");
    }
    let bad_part = |part: &str| part.is_empty() || part.starts_with('.') || part.ends_with(".lock");
    if name.ends_with('.') || name.split('/').any(bad_part) {
        return Some(
            "Parts of the name can't be empty, start or end with a dot, or end with .lock.",
        );
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_what_git_accepts() {
        for name in ["v1.0.0", "release/2024", "è-ok", "a@b"] {
            assert_eq!(name_error(name), None, "{name}");
        }
        for name in [
            "", "-d", "a b", "a..b", "a~1", "a:b", "a/", "/a", "a//b", ".a", "a.", "a.lock", "@",
            "a@{b", "a\\b",
        ] {
            assert!(name_error(name).is_some(), "{name}");
        }
    }
}
