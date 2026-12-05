use super::*;
use tree_logic::{Action, Continuation, CreatureTree, Node, NodeId, Placement};

fn node(action: Action, children: &[usize]) -> Node {
    Node {
        action,
        continuation: Continuation::Always,
        children: children.iter().copied().map(NodeId).collect(),
    }
}

fn hp(tree: &CreatureTree) -> u32 {
    match tree.nodes[tree.root.0].action {
        Action::IsHeart { hp, .. } => hp,
        _ => panic!("expected a heart"),
    }
}

fn controls_frame(
    viewer: &mut Viewer,
    ctx: &egui::Context,
    player: bool,
    events: Vec<egui::Event>,
) -> (Option<BattleCommand>, Vec<(String, egui::Pos2)>) {
    let mut command = None;
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(720.0, 900.0),
            )),
            events,
            ..Default::default()
        },
        |ui| {
            command = viewer.controls(ui);
            ui.separator();
            viewer.tree_name(ui, player);
            let tree = if player {
                &viewer.world.player
            } else {
                &viewer.world.enemy
            };
            let editable = !viewer.world.turn_in_progress() && viewer.next_auto_step_at.is_none();
            let response = tree_view::show(ui, "test-tree", tree, &[], editable, None);
            viewer.apply_edits(player, &response.edits);
        },
    );
    output.textures_delta.clear();
    let labels = output
        .shapes
        .into_iter()
        .filter_map(|shape| {
            if let egui::epaint::Shape::Text(text) = shape.shape {
                Some((
                    text.galley.job.text.clone(),
                    text.pos + text.galley.rect.center().to_vec2(),
                ))
            } else {
                None
            }
        })
        .collect();
    (command, labels)
}

fn click_control(
    viewer: &mut Viewer,
    ctx: &egui::Context,
    player: bool,
    text: &str,
) -> Option<BattleCommand> {
    let (_, labels) = controls_frame(viewer, ctx, player, vec![]);
    let pos = labels
        .into_iter()
        .find(|(label, pos)| {
            label == text && (!matches!(text, "Save" | "Load") || (pos.x < 360.0) == player)
        })
        .expect("visible control")
        .1;
    let mut command = None;
    for pressed in [true, false] {
        (command, _) = controls_frame(
            viewer,
            ctx,
            player,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    }
    command
}

fn replace_focused_text(viewer: &mut Viewer, ctx: &egui::Context, player: bool, text: &str) {
    let _ = controls_frame(viewer, ctx, player, vec![]);
    let _ = controls_frame(
        viewer,
        ctx,
        player,
        vec![
            egui::Event::Key {
                key: egui::Key::A,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            },
            egui::Event::Text(text.into()),
        ],
    );
}

#[test]
fn file_buttons_are_centered_over_their_trees_without_overlapping_battle_controls() {
    for width in [800.0, 1440.0] {
        let mut viewer = Viewer::new();
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 900.0),
                )),
                ..Default::default()
            },
            |ui| {
                assert!(viewer.controls(ui).is_none());
                ui.separator();
                ui.columns(2, |columns| {
                    viewer.tree_name(&mut columns[0], true);
                    viewer.tree_name(&mut columns[1], false);
                });
            },
        );
        output.textures_delta.clear();
        let centers = |label: &str| {
            output
                .shapes
                .iter()
                .filter_map(|shape| {
                    if let egui::epaint::Shape::Text(text) = &shape.shape
                        && text.galley.job.text == label
                    {
                        Some(text.pos + text.galley.rect.center().to_vec2())
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>()
        };
        let saves = centers("Save");
        let loads = centers("Load");
        let names = [
            centers(&viewer.world.player.name)[0],
            centers(&viewer.world.enemy.name)[0],
        ];
        assert_eq!(saves.len(), 2);
        assert_eq!(loads.len(), 2);
        for index in 0..2 {
            assert!((saves[index].x.midpoint(loads[index].x) - names[index].x).abs() < 1.0);
            assert!(saves[index].y < names[index].y);
            assert!(loads[index].y < names[index].y);
        }
        let buttons: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|shape| {
                if let egui::epaint::Shape::Rect(rect) = &shape.shape
                    && rect.fill != egui::Color32::TRANSPARENT
                    && (rect.rect.height() - 36.0).abs() < 1.0
                {
                    Some(rect.rect)
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(buttons.len(), 8);
        for (index, button) in buttons.iter().enumerate() {
            assert!(button.left() >= 0.0 && button.right() <= width);
            for other in &buttons[index + 1..] {
                assert!(!button.intersects(*other));
            }
        }
    }
}

#[test]
fn tree_names_stay_centered_while_editing_without_moving_file_buttons() {
    let mut viewer = Viewer::new();
    let ctx = egui::Context::default();
    let position = |labels: &[(String, egui::Pos2)], name: &str| {
        labels
            .iter()
            .find(|(label, _)| label == name)
            .expect("visible label")
            .1
    };
    for player in [true, false] {
        let name = if player {
            viewer.world.player.name.clone()
        } else {
            viewer.world.enemy.name.clone()
        };
        let (_, before) = controls_frame(&mut viewer, &ctx, player, vec![]);
        let center = position(&before, &name);
        assert!((center.x - 360.0).abs() < 1.0, "name center: {center:?}");

        assert!(click_control(&mut viewer, &ctx, player, &name).is_none());
        let (_, editing) = controls_frame(&mut viewer, &ctx, player, vec![]);
        assert!(position(&editing, &name).distance(center) < 1.0);
        replace_focused_text(&mut viewer, &ctx, player, "Renamed tree");
        let (_, typed) = controls_frame(&mut viewer, &ctx, player, vec![]);
        assert!(position(&typed, "Renamed tree").distance(center) < 1.0);
        for button in ["Save", "Load"] {
            let positions = |labels: &[(String, egui::Pos2)]| {
                labels
                    .iter()
                    .filter(|(label, _)| label == button)
                    .map(|(_, pos)| *pos)
                    .collect::<Vec<_>>()
            };
            let before_buttons = positions(&before);
            assert_eq!(before_buttons.len(), 2);
            assert!(before_buttons.iter().all(|pos| pos.y < center.y));
            assert_eq!(before_buttons, positions(&editing));
            assert_eq!(before_buttons, positions(&typed));
        }
        let _ = click_control(&mut viewer, &ctx, player, "Save");
    }
}

#[test]
fn names_commit_before_file_requests_and_survive_reset() {
    let mut viewer = Viewer::new();
    let ctx = egui::Context::default();
    for player in [true, false] {
        let old_name = if player {
            viewer.world.player.name.clone()
        } else {
            viewer.world.enemy.name.clone()
        };
        let new_name = format!("renamed-{old_name}");
        assert!(click_control(&mut viewer, &ctx, player, &old_name).is_none());
        replace_focused_text(&mut viewer, &ctx, player, &new_name);
        let command = click_control(&mut viewer, &ctx, player, "Save");
        assert!(
            matches!(command, Some(BattleCommand::OpenFiles { player: side, mode: FileMode::Save }) if side == player)
        );
        let (current, initial) = if player {
            (&viewer.world.player, &viewer.initial_player)
        } else {
            (&viewer.world.enemy, &viewer.initial_enemy)
        };
        assert_eq!(current.name, new_name);
        assert_eq!(initial.name, new_name);
    }
    viewer.reset();
    assert!(viewer.world.player.name.starts_with("renamed-"));
    assert!(viewer.world.enemy.name.starts_with("renamed-"));
}

#[test]
fn name_edit_escape_cancels_and_enter_commits_the_draft() {
    let mut viewer = Viewer::new();
    let ctx = egui::Context::default();
    let original = viewer.world.player.name.clone();
    let key = |key| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };

    assert!(click_control(&mut viewer, &ctx, true, &original).is_none());
    replace_focused_text(&mut viewer, &ctx, true, "cancelled");
    assert_eq!(viewer.world.player.name, original);
    assert_eq!(viewer.initial_player.name, original);
    let _ = controls_frame(&mut viewer, &ctx, true, vec![key(egui::Key::Escape)]);
    assert_eq!(viewer.world.player.name, original);
    assert_eq!(viewer.initial_player.name, original);

    assert!(click_control(&mut viewer, &ctx, true, &original).is_none());
    replace_focused_text(&mut viewer, &ctx, true, "confirmed");
    let _ = controls_frame(&mut viewer, &ctx, true, vec![key(egui::Key::Enter)]);
    assert_eq!(viewer.world.player.name, "confirmed");
    assert_eq!(viewer.initial_player.name, "confirmed");
    viewer.reset();
    assert_eq!(viewer.world.player.name, "confirmed");
}

#[test]
fn numeric_edit_commits_on_the_click_that_requests_file_selection() {
    let mut viewer = Viewer::new();
    let ctx = egui::Context::default();
    let value = hp(&viewer.world.player).to_string();
    assert!(click_control(&mut viewer, &ctx, true, &value).is_none());
    replace_focused_text(&mut viewer, &ctx, true, "12");
    assert!(matches!(
        click_control(&mut viewer, &ctx, true, "Save"),
        Some(BattleCommand::OpenFiles {
            player: true,
            mode: FileMode::Save
        })
    ));
    assert_eq!(hp(&viewer.world.player), 12);
    assert_eq!(hp(&viewer.initial_player), 12);
}

#[test]
fn file_controls_are_blocked_during_partial_turns_and_autoplay() {
    let mut viewer = Viewer::new();
    let ctx = egui::Context::default();
    viewer.step();
    for autoplay in [false, true] {
        if autoplay {
            viewer.world.turn_with_rng(&mut viewer.rng);
            viewer.play_turn(Instant::now());
        }
        for player in [true, false] {
            assert!(click_control(&mut viewer, &ctx, player, "Save").is_none());
            assert!(click_control(&mut viewer, &ctx, player, "Load").is_none());
        }
    }
    viewer.reset();
    assert!(matches!(
        click_control(&mut viewer, &ctx, false, "Load"),
        Some(BattleCommand::OpenFiles {
            player: false,
            mode: FileMode::Load
        })
    ));
}

#[test]
fn saving_overwrites_with_the_reset_configuration_without_resetting_combat() {
    let name = format!(
        "test-viewer-save-{}-{}",
        std::process::id(),
        rand::random::<u64>()
    );
    let mut viewer = Viewer::new();
    viewer.apply_edits(
        true,
        &[node_editor::Edit::Continuation(
            NodeId(0),
            Continuation::new_first(3),
        )],
    );
    let initial_hp = hp(&viewer.initial_player);
    viewer.world.turn_with_rng(&mut viewer.rng);
    viewer.world.turn_with_rng(&mut viewer.rng);
    let damaged_hp = hp(&viewer.world.player);
    assert!(damaged_hp < initial_hp);
    let mut old_file = viewer.initial_player.clone();
    old_file.name.clone_from(&name);
    old_file.nodes[0].action = Action::new_full_heart(99);
    storage::save_tree(&name, &old_file).expect("existing save");
    viewer.file_browser = Some(file_browser::open(true, FileMode::Save, &name));
    viewer.apply_file_action(file_browser::FileAction::Save(name.clone()));
    assert!(viewer.file_browser.is_none());
    assert_eq!(viewer.world.player.name, name);
    assert_eq!(viewer.initial_player.name, name);
    assert_eq!(hp(&viewer.world.player), damaged_hp);
    assert!(
        matches!(viewer.world.player.nodes[0].continuation, Continuation::First { remaining } if remaining.get() == 2)
    );
    let saved = storage::load_tree(&name).expect("saved configuration");
    assert_eq!(hp(&saved), initial_hp);
    assert!(
        matches!(saved.nodes[0].continuation, Continuation::First { remaining } if remaining.get() == 3)
    );
    std::fs::remove_file(
        storage::saved_trees_dir()
            .expect("directory")
            .join(format!("{name}.json")),
    )
    .expect("remove fixture");
}

#[test]
fn loading_changes_only_the_selected_side_and_preserves_turn_and_rng() {
    let name = format!(
        "test-viewer-load-{}-{}",
        std::process::id(),
        rand::random::<u64>()
    );
    let mut loaded = CreatureTree {
        name: name.clone(),
        root: NodeId(0),
        nodes: vec![node(Action::new_full_heart(77), &[])],
    };
    storage::save_tree(&name, &loaded).expect("save fixture");
    for player in [true, false] {
        let mut viewer = Viewer::new();
        viewer.seed = 31;
        viewer.reset();
        viewer.world.turn_with_rng(&mut viewer.rng);
        viewer.turns = 7;
        let next_turn = viewer.world.next_turn_is_player;
        let mut expected_rng = StdRng::seed_from_u64(viewer.seed);
        demo::world().turn_with_rng(&mut expected_rng);
        let opponent = if player {
            &viewer.world.enemy
        } else {
            &viewer.world.player
        };
        let opponent_name = opponent.name.clone();
        let hearts = |tree: &CreatureTree| {
            tree.nodes
                .iter()
                .filter_map(|node| {
                    if let Action::IsHeart { hp, max_hp } = node.action {
                        Some((hp, max_hp))
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>()
        };
        let opponent_hp = hearts(opponent);
        viewer.file_browser = Some(file_browser::open(player, FileMode::Load, &name));
        // Read the file again on confirmation, rather than applying the cached preview.
        loaded.nodes[0].action = Action::new_full_heart(if player { 78 } else { 79 });
        storage::save_tree(&name, &loaded).expect("update file after opening table");
        viewer.apply_file_action(file_browser::FileAction::Load(name.clone()));
        assert!(viewer.file_browser.is_none());
        let (current, initial, opponent) = if player {
            (
                &viewer.world.player,
                &viewer.initial_player,
                &viewer.world.enemy,
            )
        } else {
            (
                &viewer.world.enemy,
                &viewer.initial_enemy,
                &viewer.world.player,
            )
        };
        assert_eq!(current.name, name);
        assert_eq!(initial.name, name);
        assert_eq!(hp(current), hp(&loaded));
        assert_eq!(hp(initial), hp(&loaded));
        assert_eq!(opponent.name, opponent_name);
        assert_eq!(hearts(opponent), opponent_hp);
        assert_eq!(viewer.world.next_turn_is_player, next_turn);
        assert_eq!(viewer.turns, 7);
        assert_eq!(viewer.seed, 31);
        assert_eq!(
            rand::Rng::next_u64(&mut viewer.rng),
            rand::Rng::next_u64(&mut expected_rng)
        );
        viewer.reset();
        assert_eq!(
            hp(if player {
                &viewer.world.player
            } else {
                &viewer.world.enemy
            }),
            hp(&loaded)
        );
    }
    std::fs::remove_file(
        storage::saved_trees_dir()
            .expect("directory")
            .join(format!("{name}.json")),
    )
    .expect("remove fixture");
}

#[test]
fn deleting_a_save_keeps_the_table_open_and_does_not_remove_the_battle_tree() {
    let name = format!(
        "test-viewer-delete-{}-{}",
        std::process::id(),
        rand::random::<u64>()
    );
    let mut viewer = Viewer::new();
    viewer.initial_player.name.clone_from(&name);
    viewer.reset();
    storage::save_tree(&name, &viewer.initial_player).expect("save fixture");
    viewer.world.turn_with_rng(&mut viewer.rng);
    viewer.world.turn_with_rng(&mut viewer.rng);
    let current_hp = hp(&viewer.world.player);
    let initial_hp = hp(&viewer.initial_player);
    let next_turn = viewer.world.next_turn_is_player;
    viewer.file_browser = Some(file_browser::open(true, FileMode::Load, &name));
    // The defensive guard must also prevent deletion during autoplay.
    viewer.next_auto_step_at = Some(Instant::now());
    viewer.apply_file_action(file_browser::FileAction::Delete(name.clone()));
    assert!(storage::load_tree(&name).is_ok());
    assert!(viewer.file_browser.as_ref().expect("table").error.is_some());
    viewer.next_auto_step_at = None;
    viewer.apply_file_action(file_browser::FileAction::Delete(name.clone()));
    assert!(
        viewer
            .file_browser
            .as_ref()
            .expect("table stays open")
            .error
            .is_none()
    );
    assert_eq!(
        storage::load_tree(&name).err().expect("deleted").kind(),
        std::io::ErrorKind::NotFound
    );
    assert_eq!(viewer.world.player.name, name);
    assert_eq!(viewer.initial_player.name, name);
    assert_eq!(hp(&viewer.world.player), current_hp);
    assert_eq!(hp(&viewer.initial_player), initial_hp);
    assert_eq!(viewer.world.next_turn_is_player, next_turn);
    viewer.reset();
    assert_eq!(viewer.world.player.name, name);
    assert_eq!(hp(&viewer.world.player), initial_hp);
}

#[test]
fn failed_file_operations_keep_the_table_and_battle_unchanged() {
    let name = format!(
        "test-viewer-error-{}-{}",
        std::process::id(),
        rand::random::<u64>()
    );
    let mut viewer = Viewer::new();
    let original_name = viewer.world.player.name.clone();
    let initial_hp = hp(&viewer.world.player);
    let mut saved = viewer.initial_player.clone();
    saved.name.clone_from(&name);
    storage::save_tree(&name, &saved).expect("save fixture");
    viewer.file_browser = Some(file_browser::open(true, FileMode::Load, &name));
    let path = storage::saved_trees_dir()
        .expect("directory")
        .join(format!("{name}.json"));
    std::fs::remove_file(&path).expect("delete file after opening table");
    viewer.apply_file_action(file_browser::FileAction::Load(name.clone()));
    assert!(
        viewer
            .file_browser
            .as_ref()
            .expect("table stays open")
            .error
            .is_some()
    );
    std::fs::write(&path, "{").expect("corrupt file");
    viewer.apply_file_action(file_browser::FileAction::Load(name));
    assert!(
        viewer
            .file_browser
            .as_ref()
            .expect("table stays open")
            .error
            .is_some()
    );
    viewer.file_browser = Some(file_browser::open(true, FileMode::Save, &original_name));
    viewer.apply_file_action(file_browser::FileAction::Save("../invalid".into()));
    assert!(
        viewer
            .file_browser
            .as_ref()
            .expect("table stays open")
            .error
            .is_some()
    );
    assert_eq!(viewer.world.player.name, original_name);
    assert_eq!(viewer.initial_player.name, original_name);
    assert_eq!(hp(&viewer.world.player), initial_hp);
    assert_eq!(viewer.turns, 0);
    viewer.apply_file_action(file_browser::FileAction::Close);
    assert!(viewer.file_browser.is_none());
    std::fs::remove_file(path).expect("remove fixture");
}

fn battle_frame(
    viewer: &mut Viewer,
    ctx: &egui::Context,
    events: Vec<egui::Event>,
) -> Vec<egui::epaint::ClippedShape> {
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1440.0, 900.0),
            )),
            events,
            ..Default::default()
        },
        |ui| viewer.show(ui),
    );
    output.textures_delta.clear();
    output.shapes
}

fn battle_click(viewer: &mut Viewer, ctx: &egui::Context, pos: egui::Pos2) {
    for pressed in [true, false] {
        let _ = battle_frame(
            viewer,
            ctx,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    }
}

#[test]
fn click_move_previews_without_mutation_then_commits_or_cancels() {
    let ctx = egui::Context::default();
    let mut viewer = Viewer::new();
    let _ = battle_frame(&mut viewer, &ctx, vec![]);
    let shapes = battle_frame(&mut viewer, &ctx, vec![]);
    let handles: Vec<_> = shapes
        .iter()
        .filter_map(|shape| {
            if let egui::epaint::Shape::Path(path) = &shape.shape
                && path.fill == egui::Color32::from_rgb(80, 160, 210)
            {
                Some(path.points[0] + egui::vec2(4.0, 4.0))
            } else {
                None
            }
        })
        .collect();
    assert_eq!(
        handles.len(),
        viewer.world.player.nodes.len() + viewer.world.enemy.nodes.len() - 2,
        "roots have no move handles"
    );
    let target = shapes
        .iter()
        .find_map(|shape| {
            if let egui::epaint::Shape::Text(text) = &shape.shape
                && text.galley.job.text == "shuffle"
            {
                Some(text.pos + text.galley.rect.center().to_vec2())
            } else {
                None
            }
        })
        .expect("enemy root");
    let reset = shapes
        .iter()
        .find_map(|shape| {
            if let egui::epaint::Shape::Text(text) = &shape.shape
                && text.galley.job.text == "Reset"
            {
                Some(text.pos + text.galley.rect.center().to_vec2())
            } else {
                None
            }
        })
        .expect("reset button");
    // Player node 2 owns the delayed attack subtree.
    let source = handles[1];
    let original_counts = (
        viewer.world.player.nodes.len(),
        viewer.world.enemy.nodes.len(),
    );
    battle_click(&mut viewer, &ctx, source);
    assert_eq!(viewer.moving.as_ref().expect("picked up").node, NodeId(2));
    let shapes = battle_frame(&mut viewer, &ctx, vec![egui::Event::PointerMoved(target)]);
    let movement = viewer
        .moving
        .as_ref()
        .expect("moving")
        .target
        .expect("destination");
    assert!(!movement.to_player);
    assert!(
        matches!(movement.destination, Placement::Child { parent, .. } if parent == viewer.world.enemy.root)
    );
    assert_eq!(
        (
            viewer.world.player.nodes.len(),
            viewer.world.enemy.nodes.len()
        ),
        original_counts
    );
    assert!(shapes.iter().any(|shape| matches!(&shape.shape, egui::epaint::Shape::Rect(rect) if rect.stroke.color == egui::Color32::from_rgb(80, 200, 230))), "destination outline");
    // Repeated frames with a stationary pointer must not change the proposed destination.
    for _ in 0..3 {
        let _ = battle_frame(&mut viewer, &ctx, vec![]);
    }
    assert_eq!(
        viewer.moving.as_ref().expect("moving").target,
        Some(movement)
    );
    let _ = battle_frame(
        &mut viewer,
        &ctx,
        vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert!(viewer.moving.is_none());
    assert_eq!(
        (
            viewer.world.player.nodes.len(),
            viewer.world.enemy.nodes.len()
        ),
        original_counts
    );
    let _ = battle_frame(&mut viewer, &ctx, vec![]);
    battle_click(&mut viewer, &ctx, source);
    viewer.turns = 7;
    battle_click(&mut viewer, &ctx, reset);
    assert!(viewer.moving.is_none());
    assert_eq!(viewer.turns, 7);
    assert_eq!(
        (
            viewer.world.player.nodes.len(),
            viewer.world.enemy.nodes.len()
        ),
        original_counts
    );
    let _ = battle_frame(&mut viewer, &ctx, vec![]);
    battle_click(&mut viewer, &ctx, source);
    assert!(viewer.moving.is_some());
    let _ = battle_frame(&mut viewer, &ctx, vec![egui::Event::PointerMoved(target)]);
    battle_click(&mut viewer, &ctx, target);
    assert!(viewer.moving.is_none());
    assert_eq!(viewer.world.player.nodes.len(), original_counts.0 - 2);
    assert_eq!(viewer.world.enemy.nodes.len(), original_counts.1 + 2);
    let moved = NodeId(original_counts.1);
    assert!(
        viewer.world.enemy.nodes[viewer.world.enemy.root.0]
            .children
            .contains(&moved)
    );
    assert_eq!(viewer.world.enemy.nodes[moved.0].children.len(), 1);
    viewer.reset();
    assert_eq!(viewer.world.player.nodes.len(), original_counts.0 - 2);
    assert_eq!(viewer.world.enemy.nodes.len(), original_counts.1 + 2);
}

#[test]
fn upper_half_preview_and_click_insert_a_leaf_above_the_other_root() {
    let ctx = egui::Context::default();
    let mut viewer = Viewer::new();
    let _ = battle_frame(&mut viewer, &ctx, vec![]);
    let shapes = battle_frame(&mut viewer, &ctx, vec![]);
    let source = shapes
        .iter()
        .find_map(|shape| {
            if let egui::epaint::Shape::Path(path) = &shape.shape
                && path.fill == egui::Color32::from_rgb(80, 160, 210)
            {
                Some(path.points[0] + egui::vec2(4.0, 4.0))
            } else {
                None
            }
        })
        .expect("first player leaf handle");
    let label = shapes
        .iter()
        .find_map(|shape| {
            if let egui::epaint::Shape::Text(text) = &shape.shape
                && text.galley.job.text == "shuffle"
            {
                Some(text.pos + text.galley.rect.center().to_vec2())
            } else {
                None
            }
        })
        .expect("enemy root label");
    let upper = shapes
        .iter()
        .find_map(|shape| {
            if let egui::epaint::Shape::Rect(rect) = &shape.shape
                && rect.fill == egui::Color32::from_rgb(68, 57, 86)
                && rect.rect.contains(label)
            {
                Some(rect.rect.center_top() + egui::vec2(0.0, 10.0))
            } else {
                None
            }
        })
        .expect("upper half of enemy root");
    let old_root = viewer.world.enemy.root;
    let new_root = NodeId(viewer.world.enemy.nodes.len());
    battle_click(&mut viewer, &ctx, source);
    let shapes = battle_frame(&mut viewer, &ctx, vec![egui::Event::PointerMoved(upper)]);
    assert_eq!(
        viewer
            .moving
            .as_ref()
            .expect("moving")
            .target
            .expect("destination")
            .destination,
        Placement::Above(old_root)
    );
    assert_eq!(
        viewer.world.enemy.root, old_root,
        "preview is not committed"
    );
    assert!(shapes.iter().any(|shape| matches!(&shape.shape, egui::epaint::Shape::Rect(rect) if rect.fill == egui::Color32::from_rgba_unmultiplied(80, 200, 230, 40))), "active zone is highlighted");
    battle_click(&mut viewer, &ctx, upper);
    assert!(viewer.moving.is_none());
    assert_eq!(viewer.world.enemy.root, new_root);
    assert_eq!(
        viewer.world.enemy.nodes[new_root.0].children,
        vec![old_root]
    );
    assert_eq!(viewer.initial_enemy.root, new_root);
    assert_eq!(viewer.turns, 0);
    viewer.reset();
    assert_eq!(viewer.world.enemy.root, new_root);
    assert_eq!(
        viewer.world.enemy.nodes[new_root.0].children,
        vec![old_root]
    );
}

#[test]
fn transferring_shuffled_and_damaged_branches_keeps_reset_ids_and_state_separate() {
    let mut viewer = Viewer::new();
    viewer.initial_player.nodes = vec![
        node(Action::new_full_heart(10), &[1]),
        node(Action::None, &[2, 3]),
        node(Action::new_full_heart(10), &[]),
        node(Action::new_damage(4), &[]),
    ];
    viewer.initial_player.nodes[1].continuation = Continuation::Shuffle;
    viewer.initial_player.nodes[3].continuation = Continuation::new_first(3);
    viewer.reset();
    viewer.world.player.nodes[1].children.reverse();
    viewer.world.player.nodes[2].action = Action::IsHeart {
        hp: 3,
        max_hp: Some(10),
    };
    viewer.world.player.nodes[3].continuation = Continuation::new_first(1);
    let offset = viewer.world.enemy.nodes.len();
    let movement = BranchMove {
        from_player: true,
        node: NodeId(1),
        to_player: false,
        destination: Placement::Child {
            parent: viewer.world.enemy.root,
            before: None,
        },
    };
    viewer.next_auto_step_at = Some(Instant::now());
    viewer.apply_branch_move(movement);
    assert_eq!(viewer.world.player.nodes.len(), 4);
    viewer.next_auto_step_at = None;
    viewer.apply_branch_move(movement);
    assert_eq!(
        viewer.world.enemy.nodes[offset].children,
        vec![NodeId(offset + 2), NodeId(offset + 1)]
    );
    assert_eq!(
        viewer.initial_enemy.nodes[offset].children,
        vec![NodeId(offset + 1), NodeId(offset + 2)]
    );
    assert!(matches!(
        viewer.world.enemy.nodes[offset + 1].action,
        Action::IsHeart { hp: 3, .. }
    ));
    assert!(matches!(
        viewer.initial_enemy.nodes[offset + 1].action,
        Action::IsHeart { hp: 10, .. }
    ));
    assert!(
        matches!(viewer.world.enemy.nodes[offset + 2].continuation, Continuation::First { remaining } if remaining.get() == 1)
    );
    assert!(
        matches!(viewer.initial_enemy.nodes[offset + 2].continuation, Continuation::First { remaining } if remaining.get() == 3)
    );
    viewer.reset();
    assert!(matches!(
        viewer.world.enemy.nodes[offset + 1].action,
        Action::IsHeart { hp: 10, .. }
    ));
}

#[test]
fn playback_spaces_steps_and_stops_at_the_current_turn_boundary() {
    let mut viewer = Viewer::new();
    viewer.world = World::new(
        CreatureTree {
            name: "test".into(),
            root: NodeId(0),
            nodes: vec![
                node(Action::new_full_heart(10), &[1, 2]),
                node(Action::new_damage(1), &[]),
                node(Action::new_damage(1), &[]),
            ],
        },
        CreatureTree {
            name: "test".into(),
            root: NodeId(0),
            nodes: vec![
                node(Action::new_full_heart(10), &[1]),
                node(Action::new_damage(4), &[]),
            ],
        },
    );
    viewer.step(); // Start the turn manually; autoplay must resume it, not restart it.
    let start = Instant::now();
    viewer.play_turn(start);
    viewer.advance_playback(start + Duration::from_millis(100));
    assert_eq!(hp(&viewer.world.enemy), 10);

    // A stalled frame must not run all overdue actions at once.
    viewer.advance_playback(start + Duration::from_secs(20));
    assert_eq!(hp(&viewer.world.enemy), 9);
    assert_eq!(viewer.turns, 0);
    viewer.advance_playback(start + Duration::from_millis(20_100));
    assert_eq!(hp(&viewer.world.enemy), 9);

    viewer.advance_playback(start + Duration::from_secs(21));
    assert_eq!(hp(&viewer.world.enemy), 8);
    assert_eq!(viewer.turns, 1);
    assert!(!viewer.world.next_turn_is_player);
    assert!(viewer.next_auto_step_at.is_none());

    viewer.advance_playback(start + Duration::from_secs(100));
    assert_eq!(viewer.world.next_step_path(), [NodeId(0)]);
    assert_eq!(hp(&viewer.world.player), 10);
    assert_eq!(viewer.turns, 1);
}

#[test]
fn reset_cancels_pending_playback() {
    let mut viewer = Viewer::new();
    viewer.step();
    let start = Instant::now();
    viewer.play_turn(start);
    viewer.reset();

    let next = viewer.world.next_step_path();
    viewer.advance_playback(start + Duration::from_secs(100));
    assert_eq!(viewer.world.next_step_path(), next);
    assert_eq!(viewer.turns, 0);
    assert!(viewer.next_auto_step_at.is_none());
}

#[test]
fn edits_survive_reset_without_saving_combat_damage_or_consumed_counters() {
    use node_editor::{Edit, Number};
    let mut viewer = Viewer::new();
    viewer.apply_edits(
        true,
        &[Edit::Continuation(NodeId(0), Continuation::new_first(3))],
    );
    let initial_hp = hp(&viewer.world.player);
    viewer.world.turn_with_rng(&mut viewer.rng);
    viewer.world.turn_with_rng(&mut viewer.rng);
    let damaged_hp = hp(&viewer.world.player);
    assert!(damaged_hp < initial_hp);

    let player_child = NodeId(viewer.world.player.nodes.len());
    let enemy_child = NodeId(viewer.world.enemy.nodes.len());
    viewer.apply_edits(
        true,
        &[
            Edit::AddChild(NodeId(0)),
            Edit::Action(player_child, Action::new_damage(1)),
            Edit::Number(player_child, Number::Amount, 17),
        ],
    );
    viewer.apply_edits(
        false,
        &[
            Edit::AddChild(NodeId(0)),
            Edit::Action(enemy_child, Action::new_heal(2)),
        ],
    );
    assert_eq!(hp(&viewer.world.player), damaged_hp);
    assert!(
        matches!(viewer.world.player.nodes[0].continuation, Continuation::First { remaining } if remaining.get() == 2)
    );

    viewer.seed = 42;
    viewer.reset();
    assert_eq!(hp(&viewer.world.player), initial_hp);
    assert!(
        matches!(viewer.world.player.nodes[0].continuation, Continuation::First { remaining } if remaining.get() == 3)
    );
    assert!(
        viewer.world.player.nodes[0]
            .children
            .contains(&player_child)
    );
    assert!(viewer.world.enemy.nodes[0].children.contains(&enemy_child));
    assert!(matches!(
        viewer.world.player.nodes[player_child.0].action,
        Action::Damage { amount: 17 }
    ));
    assert!(matches!(
        viewer.world.enemy.nodes[enemy_child.0].action,
        Action::HealSelf { amount: 2 }
    ));
}

#[test]
fn clearing_max_hp_shows_infinity_and_can_be_cancelled_or_restored_to_a_number() {
    use node_editor::{Edit, Number};
    let mut viewer = Viewer::new();
    let ctx = egui::Context::default();
    viewer.apply_edits(
        true,
        &[
            Edit::Number(NodeId(0), Number::MaxHp, 37),
            Edit::Number(NodeId(0), Number::Hp, 11),
        ],
    );
    for cancel in [true, false] {
        let _ = click_control(&mut viewer, &ctx, true, "37");
        let _ = controls_frame(&mut viewer, &ctx, true, vec![]);
        let _ = controls_frame(
            &mut viewer,
            &ctx,
            true,
            vec![
                egui::Event::Key {
                    key: egui::Key::A,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::COMMAND,
                },
                egui::Event::Key {
                    key: egui::Key::Backspace,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        let (_, labels) = controls_frame(&mut viewer, &ctx, true, vec![]);
        assert!(
            labels.iter().any(|(label, _)| label == "∞"),
            "an empty draft shows the infinity hint"
        );
        assert!(matches!(
            viewer.world.player.nodes[0].action,
            Action::IsHeart {
                hp: 11,
                max_hp: Some(37)
            }
        ));
        if cancel {
            let _ = controls_frame(
                &mut viewer,
                &ctx,
                true,
                vec![egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            assert!(matches!(
                viewer.world.player.nodes[0].action,
                Action::IsHeart {
                    max_hp: Some(37),
                    ..
                }
            ));
        } else {
            assert!(matches!(
                click_control(&mut viewer, &ctx, true, "Save"),
                Some(BattleCommand::OpenFiles { .. })
            ));
        }
    }
    assert!(matches!(
        viewer.world.player.nodes[0].action,
        Action::IsHeart {
            hp: 11,
            max_hp: None
        }
    ));
    assert!(matches!(
        viewer.initial_player.nodes[0].action,
        Action::IsHeart {
            hp: 11,
            max_hp: None
        }
    ));
    viewer.reset();
    let (_, labels) = controls_frame(&mut viewer, &ctx, true, vec![]);
    assert!(labels.iter().any(|(label, _)| label == "∞"));
    // Neither lowering the maximum nor editing HP clamps the other field.
    for (old, value) in [("11", "50"), ("∞", "20"), ("50", "60")] {
        let _ = click_control(&mut viewer, &ctx, true, old);
        replace_focused_text(&mut viewer, &ctx, true, value);
        let _ = controls_frame(
            &mut viewer,
            &ctx,
            true,
            vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        if old == "11" {
            assert!(matches!(
                viewer.world.player.nodes[0].action,
                Action::IsHeart {
                    hp: 50,
                    max_hp: None
                }
            ));
        }
    }
    assert!(matches!(
        viewer.world.player.nodes[0].action,
        Action::IsHeart {
            hp: 60,
            max_hp: Some(20)
        }
    ));
    assert!(matches!(
        viewer.initial_player.nodes[0].action,
        Action::IsHeart {
            hp: 60,
            max_hp: Some(20)
        }
    ));
    viewer.reset();
    assert!(matches!(
        viewer.world.player.nodes[0].action,
        Action::IsHeart {
            hp: 60,
            max_hp: Some(20)
        }
    ));
}

#[test]
fn periodic_parameters_edit_independently_and_reset_restores_the_configured_delay() {
    use node_editor::{Edit, Number};
    let mut viewer = Viewer::new();
    let ctx = egui::Context::default();
    viewer.apply_edits(
        true,
        &[Edit::Continuation(
            NodeId(0),
            Continuation::new_period(11, 13),
        )],
    );
    for (old, value) in [("13", "5"), ("11", "0")] {
        let _ = click_control(&mut viewer, &ctx, true, old);
        replace_focused_text(&mut viewer, &ctx, true, value);
        let _ = controls_frame(
            &mut viewer,
            &ctx,
            true,
            vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
    }
    assert!(
        matches!(viewer.world.player.nodes[0].continuation, Continuation::Period { period, remaining: 0 } if period.get() == 5)
    );
    assert!(
        matches!(viewer.initial_player.nodes[0].continuation, Continuation::Period { period, remaining: 0 } if period.get() == 5)
    );
    viewer.world.turn_with_rng(&mut viewer.rng);
    assert!(matches!(
        viewer.world.player.nodes[0].continuation,
        Continuation::Period { remaining: 4, .. }
    ));
    // Changing the period does not overwrite the current countdown or copy it to the reset tree.
    viewer.apply_edits(true, &[Edit::Number(NodeId(0), Number::Period, 0)]);
    assert!(
        matches!(viewer.world.player.nodes[0].continuation, Continuation::Period { period, remaining: 4 } if period.get() == 1)
    );
    viewer.reset();
    assert!(
        matches!(viewer.world.player.nodes[0].continuation, Continuation::Period { period, remaining: 0 } if period.get() == 1)
    );
}

#[test]
fn editing_is_blocked_during_partial_turns_and_scheduled_playback() {
    use node_editor::Edit;
    let mut viewer = Viewer::new();
    let count = viewer.world.player.nodes.len();
    viewer.step();
    viewer.apply_edits(true, &[Edit::Delete(NodeId(1))]);
    assert_eq!(viewer.world.player.nodes.len(), count);
    assert_eq!(viewer.initial_player.nodes.len(), count);

    viewer.world.turn_with_rng(&mut viewer.rng);
    viewer.apply_edits(true, &[Edit::AddChild(NodeId(0))]);
    assert_eq!(viewer.world.player.nodes.len(), count + 1);
    viewer.play_turn(Instant::now());
    viewer.apply_edits(true, &[Edit::Delete(NodeId(1))]);
    assert_eq!(viewer.world.player.nodes.len(), count + 1);
}

#[test]
fn deleting_branches_remaps_both_trees_and_survives_reset() {
    use node_editor::{Edit, Number};
    let tree = CreatureTree {
        name: "test".into(),
        root: NodeId(5),
        nodes: vec![
            node(Action::new_damage(40), &[]),
            node(Action::new_damage(2), &[0]),
            node(Action::new_damage(3), &[]),
            node(Action::new_damage(4), &[]),
            node(Action::new_heal(1), &[]),
            node(Action::new_full_heart(20), &[1, 2, 3, 4]),
        ],
    };
    let mut viewer = Viewer::new();
    viewer.initial_player = tree.clone();
    viewer.initial_enemy = tree;
    viewer.reset();
    // Combat can change child order without changing IDs in the reset configuration.
    viewer.world.player.nodes[5].children.reverse();
    viewer.world.enemy.nodes[5].children.reverse();
    for player in [true, false] {
        viewer.apply_edits(
            player,
            &[
                Edit::Delete(NodeId(1)),
                // A numeric field can commit on the same click as a deletion.
                Edit::Number(NodeId(2), Number::Amount, 7),
                Edit::Delete(NodeId(0)), // Already part of the deleted branch.
                Edit::Delete(NodeId(3)),
                Edit::Delete(NodeId(5)), // The root is protected.
                Edit::AddChild(NodeId(5)),
            ],
        );
    }
    for tree in [&viewer.world.player, &viewer.world.enemy] {
        assert_eq!(tree.nodes.len(), 4);
        assert_eq!(tree.root, NodeId(2));
        assert_eq!(tree.nodes[2].children, [NodeId(1), NodeId(0), NodeId(3)]);
        assert!(matches!(tree.nodes[0].action, Action::Damage { amount: 7 }));
        assert!(matches!(tree.nodes[3].action, Action::None));
    }

    viewer.reset();
    for tree in [&viewer.world.player, &viewer.world.enemy] {
        assert_eq!(tree.nodes.len(), 4);
        assert_eq!(tree.root, NodeId(2));
        assert_eq!(tree.nodes[2].children, [NodeId(0), NodeId(1), NodeId(3)]);
    }
    assert_eq!(viewer.world.next_step_path(), [NodeId(2)]);
    viewer.world.turn_with_rng(&mut viewer.rng);
    assert_eq!(hp(&viewer.world.enemy), 13); // Only the surviving attack runs.
}
