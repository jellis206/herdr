use super::*;

/// Two panes side by side, `pane_1` focused.
fn two_pane_state(focus_follows_mouse: bool) -> ClientShellState {
    let mut config = Config::default();
    config.ui.focus_follows_mouse = focus_follows_mouse;
    let mut state = ClientShellState::new(ClientShellConfig::from_config(&config));

    let mut projected = snapshot();
    let mut second = projected.panes[0].clone();
    second.pane_id = "pane_2".into();
    second.focused = false;
    projected.panes.push(second);
    state.set_snapshot(Box::new(projected));

    state.set_pane_surface(two_pane_surface(1, "pane_1"));
    state.compose(106, 20).unwrap();
    assert_eq!(state.hits.panes.len(), 2);
    state
}

fn two_pane_surface(revision: u64, focused: &str) -> PaneSurfaceFrame {
    let mut surface = surface();
    surface.projection_revision = revision;
    surface.surface_revision = revision;
    surface.frame = FrameData::from_ratatui_buffer_with_hyperlinks(
        &Buffer::with_lines(["LEFTRIGH", "PANEPANE"]),
        None,
        &[],
    );
    let mut second = surface.panes[0].clone();
    second.pane_id = "pane_2".into();
    second.rect.x = 4;
    second.inner_rect.x = 4;
    surface.panes.push(second);
    for pane in &mut surface.panes {
        pane.focused = pane.pane_id == focused;
    }
    surface
}

fn pane_point(state: &ClientShellState, pane_id: &str, col: u16) -> (u16, u16) {
    let hit = state
        .hits
        .panes
        .iter()
        .find(|hit| hit.pane_id == pane_id)
        .unwrap();
    (hit.inner_rect.x + col, hit.inner_rect.y)
}

fn mouse(
    state: &mut ClientShellState,
    kind: MouseEventKind,
    (column, row): (u16, u16),
) -> ClientShellInput {
    let mut outcome = ClientShellInput::default();
    state.handle_mouse(
        MouseEvent {
            kind,
            column,
            row,
            modifiers: KeyModifiers::NONE,
        },
        &mut outcome,
    );
    outcome
}

fn focused_by(outcome: &ClientShellInput) -> Option<&str> {
    outcome.actions.iter().find_map(|action| match action {
        ClientShellAction::Endpoint { request, .. } => match &request.method {
            crate::api::schema::Method::PaneFocus(target) => Some(target.pane_id.as_str()),
            _ => None,
        },
        _ => None,
    })
}

fn focus(state: &mut ClientShellState, pane_id: &str) {
    let mut projected = (**state.snapshot.as_ref().unwrap()).clone();
    projected.revision += 1;
    projected.focused_pane_id = Some(pane_id.into());
    for pane in &mut projected.panes {
        pane.focused = pane.pane_id == pane_id;
    }
    let revision = projected.revision;
    state.set_snapshot(Box::new(projected));
    state.set_pane_surface(two_pane_surface(revision, pane_id));
    state.compose(106, 20).unwrap();
    assert_eq!(state.hits.panes.len(), 2);
}

#[test]
fn moving_into_another_pane_focuses_it() {
    let mut state = two_pane_state(true);
    let left = pane_point(&state, "pane_1", 1);
    let right = pane_point(&state, "pane_2", 1);

    assert_eq!(
        focused_by(&mouse(&mut state, MouseEventKind::Moved, left)),
        None
    );
    assert_eq!(
        focused_by(&mouse(&mut state, MouseEventKind::Moved, right)),
        Some("pane_2")
    );
}

#[test]
fn off_by_default() {
    let mut state = two_pane_state(false);
    let left = pane_point(&state, "pane_1", 1);
    let right = pane_point(&state, "pane_2", 1);

    mouse(&mut state, MouseEventKind::Moved, left);
    assert_eq!(
        focused_by(&mouse(&mut state, MouseEventKind::Moved, right)),
        None
    );
}

#[test]
fn first_motion_with_no_known_pointer_does_not_focus() {
    let mut state = two_pane_state(true);
    let right = pane_point(&state, "pane_2", 1);

    assert_eq!(
        focused_by(&mouse(&mut state, MouseEventKind::Moved, right)),
        None
    );
}

#[test]
fn pointer_resting_in_a_pane_does_not_take_keyboard_focus_back() {
    let mut state = two_pane_state(true);
    let left = pane_point(&state, "pane_1", 1);
    let right = pane_point(&state, "pane_2", 1);
    mouse(&mut state, MouseEventKind::Moved, left);
    mouse(&mut state, MouseEventKind::Moved, right);
    focus(&mut state, "pane_1");

    let nudged = pane_point(&state, "pane_2", 2);
    assert_eq!(
        focused_by(&mouse(&mut state, MouseEventKind::Moved, nudged)),
        None
    );

    // Leaving and coming back is a real crossing again.
    mouse(&mut state, MouseEventKind::Moved, left);
    assert_eq!(
        focused_by(&mouse(&mut state, MouseEventKind::Moved, right)),
        Some("pane_2")
    );
}

#[test]
fn dragging_across_panes_does_not_focus() {
    let mut state = two_pane_state(true);
    let left = pane_point(&state, "pane_1", 1);
    let right = pane_point(&state, "pane_2", 1);
    mouse(&mut state, MouseEventKind::Moved, left);
    mouse(&mut state, MouseEventKind::Down(MouseButton::Left), left);

    assert_eq!(
        focused_by(&mouse(
            &mut state,
            MouseEventKind::Drag(MouseButton::Left),
            right
        )),
        None
    );
    // The button comes up over the other pane; the pointer is already there.
    mouse(&mut state, MouseEventKind::Up(MouseButton::Left), right);
    let nudged = pane_point(&state, "pane_2", 2);
    assert_eq!(
        focused_by(&mouse(&mut state, MouseEventKind::Moved, nudged)),
        None
    );
}
