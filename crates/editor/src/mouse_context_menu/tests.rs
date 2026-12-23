use super::{
    menu::{MenuState, editor_menu, google_search_url},
    node::MenuNode,
};
use gpui::WeakEntity;

fn state() -> MenuState {
    MenuState {
        editor: WeakEntity::new_invalid(),
        run_to_cursor: false,
        evaluate_selection: false,
        format_selections: false,
        ai_enabled: true,
        selected_text: None,
        has_local_file: true,
        is_markdown: false,
        is_svg: false,
        in_repository: false,
        can_roll_back: false,
        compare_with_branch: None,
    }
}

/// Finds an entry by label at any depth: `Some(disabled)` when present.
fn find(nodes: &[MenuNode], name: &str) -> Option<bool> {
    nodes.iter().find_map(|node| match node {
        MenuNode::Separator => None,
        MenuNode::Action {
            label, disabled, ..
        }
        | MenuNode::Handler {
            label, disabled, ..
        } => (&**label == name).then_some(*disabled),
        MenuNode::Submenu { label, children } => {
            if &**label == name {
                Some(false)
            } else {
                find(children, name)
            }
        }
    })
}

#[test]
fn test_menu_outside_a_repository() {
    let menu = editor_menu(&state());

    assert_eq!(find(&menu, "Git"), None);
    assert_eq!(find(&menu, "Local History"), Some(false));
    assert_eq!(find(&menu, "Open Permalink"), Some(true));
    assert_eq!(find(&menu, "Copy Path"), Some(false));
}

#[test]
fn test_menu_in_a_repository() {
    let mut state = state();
    state.in_repository = true;
    let menu = editor_menu(&state);
    assert_eq!(find(&menu, "Commit File..."), Some(false));
    assert_eq!(find(&menu, "Rollback..."), Some(true));

    state.can_roll_back = true;
    assert_eq!(find(&editor_menu(&state), "Rollback..."), Some(false));
}

#[test]
fn test_menu_with_and_without_selection() {
    let mut state = state();
    let menu = editor_menu(&state);
    assert_eq!(find(&menu, "Search with Google"), None);
    assert_eq!(find(&menu, "Add Selection to Chat"), Some(true));
    assert_eq!(find(&menu, "Show History for Selection..."), Some(true));

    state.selected_text = Some("text".into());
    let menu = editor_menu(&state);
    assert_eq!(find(&menu, "Search with Google"), Some(false));
    assert_eq!(find(&menu, "Add Selection to Chat"), Some(false));
    assert_eq!(find(&menu, "Show History for Selection..."), Some(false));
}

#[test]
fn test_menu_with_ai_disabled() {
    let mut state = state();
    state.ai_enabled = false;
    assert_eq!(find(&editor_menu(&state), "AI"), None);
}

#[test]
fn test_separators_are_never_adjacent_or_at_the_edges() {
    for (ai_enabled, selected_text) in [
        (true, None),
        (false, None),
        (true, Some("text".to_string())),
        (false, Some("text".to_string())),
    ] {
        let mut state = state();
        state.ai_enabled = ai_enabled;
        state.selected_text = selected_text;
        let separators = editor_menu(&state)
            .iter()
            .map(|node| matches!(node, MenuNode::Separator))
            .collect::<Vec<_>>();
        assert!(!separators.windows(2).any(|pair| pair[0] && pair[1]));
        assert_eq!(separators.first(), Some(&false));
        assert_eq!(separators.last(), Some(&false));
    }
}

#[test]
fn test_google_search_url_is_encoded() {
    assert_eq!(
        google_search_url(" a & b?\n"),
        "https://www.google.com/search?q=a%20%26%20b%3F"
    );
}
