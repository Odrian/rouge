use super::*;
use tree_logic::{Action, Continuation, CreatureTree, Node, NodeId};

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
