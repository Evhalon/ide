fn count(count: usize, singular: &str) -> String {
    let plural = if count == 1 { "" } else { "s" };
    match count {
        0 => format!("No {singular}s"),
        _ => format!("{count} {singular}{plural}"),
    }
}

/// The counter of the toolbar, for example "2 changes. 1 conflict."
pub fn summary((changes, conflicts): (usize, usize)) -> String {
    if changes == 0 && conflicts == 0 {
        return "Everything is resolved.".into();
    }
    format!(
        "{}. {}.",
        count(changes, "change"),
        count(conflicts, "conflict")
    )
}

/// What the confirmation dialog says is still to be handled.
pub fn unhandled_detail((changes, conflicts): (usize, usize)) -> String {
    format!(
        "{} and {} are still to be handled. They will keep the text now shown in the result.",
        count(changes, "change"),
        count(conflicts, "conflict").to_lowercase()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_use_the_right_number() {
        assert_eq!(summary((2, 1)), "2 changes. 1 conflict.");
        assert_eq!(summary((0, 1)), "No changes. 1 conflict.");
        assert_eq!(summary((1, 0)), "1 change. No conflicts.");
        assert_eq!(summary((0, 0)), "Everything is resolved.");
    }
}
