use gpui::{Action, App, FocusHandle, SharedString, Window};
use std::rc::Rc;
use ui::{ContextMenu, ContextMenuEntry};

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;

/// Description of the menu, kept apart from its rendering so that its contents can be tested.
pub(super) enum MenuNode {
    Separator,
    Action {
        label: SharedString,
        action: Box<dyn Action>,
        disabled: bool,
    },
    Handler {
        label: SharedString,
        handler: Handler,
        disabled: bool,
    },
    Submenu {
        label: SharedString,
        children: Rc<[MenuNode]>,
    },
}

pub(super) fn action(label: impl Into<SharedString>, action: impl Action) -> MenuNode {
    MenuNode::Action {
        label: label.into(),
        action: Box::new(action),
        disabled: false,
    }
}

pub(super) fn handler(
    label: impl Into<SharedString>,
    handler: impl Fn(&mut Window, &mut App) + 'static,
) -> MenuNode {
    MenuNode::Handler {
        label: label.into(),
        handler: Rc::new(handler),
        disabled: false,
    }
}

pub(super) fn submenu(label: impl Into<SharedString>, children: Vec<MenuNode>) -> MenuNode {
    MenuNode::Submenu {
        label: label.into(),
        children: children.into(),
    }
}

impl MenuNode {
    pub(super) fn disabled_when(mut self, condition: bool) -> Self {
        match &mut self {
            Self::Action { disabled, .. } | Self::Handler { disabled, .. } => {
                *disabled |= condition;
            }
            Self::Separator | Self::Submenu { .. } => {}
        }
        self
    }

    /// Disables the actions nobody would handle. Must run while the editor still has the focus,
    /// because opening a submenu moves it.
    pub(super) fn disable_unavailable(&mut self, window: &Window, cx: &App) {
        match self {
            Self::Action {
                action, disabled, ..
            } => *disabled |= !window.is_action_available(&**action, cx),
            Self::Submenu { children, .. } => {
                if let Some(children) = Rc::get_mut(children) {
                    for child in children {
                        child.disable_unavailable(window, cx);
                    }
                }
            }
            Self::Separator | Self::Handler { .. } => {}
        }
    }
}

pub(super) fn render(
    mut menu: ContextMenu,
    nodes: &[MenuNode],
    focus: Option<FocusHandle>,
) -> ContextMenu {
    for node in nodes {
        menu = match node {
            MenuNode::Separator => menu.separator(),
            MenuNode::Action {
                label,
                action,
                disabled,
            } => menu.action_disabled_when(*disabled, label.clone(), action.boxed_clone()),
            MenuNode::Handler {
                label,
                handler,
                disabled,
            } => {
                let handler = handler.clone();
                let focus = focus.clone();
                menu.item(
                    ContextMenuEntry::new(label.clone())
                        .disabled(*disabled)
                        .handler(move |window, cx| {
                            if let Some(focus) = &focus {
                                window.focus(focus, cx);
                            }
                            handler(window, cx);
                        }),
                )
            }
            MenuNode::Submenu { label, children } => {
                let children = children.clone();
                let focus = focus.clone();
                menu.submenu(label.clone(), move |menu, _, _| {
                    render(menu, &children, focus.clone())
                })
            }
        };
    }
    match focus {
        Some(focus) => menu.context(focus),
        None => menu,
    }
}
