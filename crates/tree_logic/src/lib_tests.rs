use super::*;
use rand::{SeedableRng as _, rngs::StdRng};

fn node(action: Action, children: &[usize]) -> Node {
    Node {
        action,
        continuation: Continuation::Always,
        children: children.iter().copied().map(NodeId).collect(),
    }
}

fn heart(hp: u32, children: &[usize]) -> Node {
    node(
        Action::IsHeart {
            hp,
            max_hp: Some(10),
        },
        children,
    )
}

fn hp(tree: &CreatureTree, index: usize) -> u32 {
    match tree.nodes[index].action {
        Action::IsHeart { hp, .. } => hp,
        _ => panic!("expected heart"),
    }
}

#[test]
fn tree_files_preserve_combat_state_and_overwrite_after_branch_deletion() {
    let name = format!(
        "test-roundtrip-{}-{}",
        std::process::id(),
        rand::random::<u64>()
    );
    let path = storage::saved_trees_dir()
        .expect("storage directory")
        .join(format!("{name}.json"));
    let mut tree = CreatureTree {
        name: name.clone(),
        root: NodeId(2),
        nodes: vec![
            node(Action::new_damage(99), &[]),
            node(Action::new_heal(3), &[]),
            heart(6, &[4, 1, 3, 5, 6, 7]),
            node(Action::None, &[0]),
            node(Action::new_damage(2), &[]),
            node(Action::None, &[]),
            heart(0, &[]),
            node(Action::None, &[]),
        ],
    };
    tree.nodes[2].action = Action::IsHeart {
        hp: 6,
        max_hp: None,
    };
    tree.nodes[1].continuation = Continuation::new_first(2);
    tree.nodes[2].continuation = Continuation::Shuffle;
    tree.nodes[3].continuation = Continuation::Never;
    tree.nodes[4].continuation = Continuation::new_after(2);
    tree.nodes[7].continuation = Continuation::new_period(2, 3);

    storage::save_tree(&name, &tree).expect("save tree and create directory");
    assert!(path.is_file());
    let loaded = storage::load_tree(&name).expect("load tree");
    assert_eq!(
        serde_json::to_value(&tree).expect("tree JSON"),
        serde_json::to_value(&loaded).expect("loaded JSON")
    );

    let enemy = CreatureTree {
        name: "test".into(),
        root: NodeId(0),
        nodes: vec![node(Action::new_full_heart(100), &[])],
    };
    let mut original = World::new(tree, enemy.clone());
    let mut restored = World::new(loaded, enemy);
    original.turn_with_rng(&mut StdRng::seed_from_u64(42));
    restored.turn_with_rng(&mut StdRng::seed_from_u64(42));
    assert_eq!(hp(&restored.enemy, 0), 98);
    assert_eq!(hp(&restored.player, 2), 9);
    assert_eq!(
        serde_json::to_value(&original.player).expect("original state"),
        serde_json::to_value(&restored.player).expect("restored state")
    );

    restored.player.delete_branches(&[NodeId(3)]);
    storage::save_tree(&name, &restored.player).expect("overwrite tree");
    let loaded = storage::load_tree(&name).expect("load overwritten tree");
    assert_eq!(loaded.nodes.len(), 6);
    assert_eq!(loaded.root, NodeId(1));
    assert_eq!(
        serde_json::to_value(&restored.player).expect("saved state"),
        serde_json::to_value(&loaded).expect("overwritten state")
    );
    std::fs::remove_file(path).expect("remove test file");
}

#[test]
fn tree_storage_reports_file_errors_and_rejects_paths_as_names() {
    use std::{fs, io::ErrorKind};
    let executable = std::env::current_exe().expect("test executable path");
    assert_eq!(
        storage::saved_trees_dir().expect("storage directory"),
        executable
            .parent()
            .expect("executable directory")
            .join("saved_trees")
    );

    let directory = storage::saved_trees_dir().expect("storage directory");
    let name = format!(
        "test-errors-{}-{}",
        std::process::id(),
        rand::random::<u64>()
    );
    let path = directory.join(format!("{name}.json"));
    let mut tree = CreatureTree {
        name: name.clone(),
        root: NodeId(0),
        nodes: vec![heart(5, &[])],
    };
    assert_eq!(
        storage::load_tree(&name)
            .err()
            .expect("missing file error")
            .kind(),
        ErrorKind::NotFound
    );
    assert!(!path.exists());
    for name in [
        "",
        " ",
        ".",
        "..",
        "../escape",
        "nested/tree",
        "/absolute",
        "nested\\tree",
        "C:escape",
        "bad\0name",
    ] {
        tree.name = name.into();
        assert_eq!(
            storage::save_tree(name, &tree)
                .expect_err("invalid name")
                .kind(),
            ErrorKind::InvalidInput
        );
        assert_eq!(
            storage::load_tree(name).err().expect("invalid name").kind(),
            ErrorKind::InvalidInput
        );
        assert_eq!(
            storage::delete_tree(name).expect_err("invalid name").kind(),
            ErrorKind::InvalidInput
        );
    }
    assert!(!path.exists());

    tree.name = name.clone();
    fs::create_dir_all(&directory).expect("create test directory");
    let zero_counter = serde_json::json!({
        "name": name,
        "root": 0,
        "nodes": [{"action": "None", "continuation": {"After": {"remaining": 0}}, "children": []}]
    })
    .to_string();
    let zero_period = serde_json::json!({
        "name": name,
        "root": 0,
        "nodes": [{"action": "None", "continuation": {"Period": {"period": 0, "remaining": 0}}, "children": []}]
    }).to_string();
    for invalid_json in [
        "{",
        &zero_period,
        r#"{"root":0,"nodes":[{"action":"None","continuation":"Always","children":[]}]}"#,
        &zero_counter,
    ] {
        fs::write(&path, invalid_json).expect("write invalid file");
        assert_eq!(
            storage::load_tree(&name)
                .err()
                .expect("invalid tree data")
                .kind(),
            ErrorKind::InvalidData
        );
    }
    fs::remove_file(&path).expect("remove invalid file");
    fs::create_dir(&path).expect("create conflicting directory");
    assert!(storage::save_tree(&name, &tree).is_err());
    assert!(path.is_dir());
    fs::remove_dir(path).expect("remove test directory");
}

#[test]
fn tree_listing_keeps_invalid_saves_visible_and_name_mismatches_do_not_overwrite_files() {
    use std::{fs, io::ErrorKind};
    let directory = storage::saved_trees_dir().expect("storage directory");
    let prefix = format!("test-list-{}-{}", std::process::id(), rand::random::<u64>());
    let first = format!("{prefix}-a");
    let invalid = format!("{prefix}-m");
    let last = format!("{prefix}-z");
    let mut tree = CreatureTree {
        name: last.clone(),
        root: NodeId(0),
        nodes: vec![heart(5, &[])],
    };
    storage::save_tree(&last, &tree).expect("save last name first");
    tree.name = first.clone();
    storage::save_tree(&first, &tree).expect("save first name last");
    let path = directory.join(format!("{first}.json"));
    let original = fs::read(&path).expect("read original file");

    tree.name = last.clone();
    assert_eq!(
        storage::save_tree(&first, &tree)
            .expect_err("mismatched save name")
            .kind(),
        ErrorKind::InvalidInput
    );
    assert_eq!(fs::read(&path).expect("read untouched file"), original);
    fs::write(directory.join(format!("{invalid}.json")), &original)
        .expect("write mismatched JSON name");
    assert_eq!(
        storage::load_tree(&invalid)
            .err()
            .expect("mismatched load name")
            .kind(),
        ErrorKind::InvalidData
    );

    let non_json = directory.join(format!("{prefix}.txt"));
    let subdirectory = directory.join(format!("{prefix}-directory.json"));
    fs::write(&non_json, "not a tree").expect("write unrelated file");
    fs::create_dir(&subdirectory).expect("create unrelated directory");
    let names: Vec<_> = storage::list_trees()
        .expect("list tree files")
        .into_iter()
        .filter(|name| name.starts_with(&prefix))
        .collect();
    assert_eq!(names, [first.clone(), invalid.clone(), last.clone()]);

    for name in [first, invalid, last] {
        fs::remove_file(directory.join(format!("{name}.json"))).expect("remove tree file");
    }
    fs::remove_file(non_json).expect("remove unrelated file");
    fs::remove_dir(subdirectory).expect("remove unrelated directory");
}

#[test]
fn deleting_branches_removes_blocked_descendants_and_preserves_surviving_links() {
    let mut blocked = node(Action::None, &[0]);
    blocked.continuation = Continuation::Never;
    let mut tree = CreatureTree {
        name: "test".into(),
        root: NodeId(4),
        nodes: vec![
            node(Action::new_damage(99), &[]),
            heart(1, &[]),
            blocked,
            heart(7, &[]),
            node(Action::None, &[2, 3, 1]),
        ],
    };

    // Root deletion is ignored; overlapping and repeated branches are removed once.
    tree.delete_branches(&[NodeId(4), NodeId(2), NodeId(0), NodeId(2)]);
    assert_eq!(tree.nodes.len(), 3);
    assert_eq!(tree.root, NodeId(2));
    assert_eq!(tree.nodes[2].children, [NodeId(1), NodeId(0)]);
    assert_eq!(hp(&tree, 0), 1);
    assert_eq!(hp(&tree, 1), 7);
    assert!(!tree.is_dead());

    tree.delete_branches(&[NodeId(0), NodeId(1)]);
    assert_eq!(tree.nodes.len(), 1);
    assert_eq!(tree.root, NodeId(0));
    assert!(tree.nodes[0].children.is_empty());
    assert!(tree.is_dead());
}

#[test]
fn branch_moves_reorder_reparent_and_transfer_blocked_descendants() {
    let mut player = CreatureTree {
        name: "player".into(),
        root: NodeId(0),
        nodes: vec![
            heart(10, &[1, 2]),
            node(Action::None, &[3]),
            heart(5, &[]),
            node(Action::new_damage(7), &[]),
        ],
    };
    player.nodes[1].continuation = Continuation::Never;
    let mut enemy = CreatureTree {
        name: "enemy".into(),
        root: NodeId(0),
        nodes: vec![heart(10, &[])],
    };
    let reorder = BranchMove {
        from_player: true,
        node: NodeId(2),
        to_player: true,
        destination: Placement::Child {
            parent: NodeId(0),
            before: Some(NodeId(1)),
        },
    };
    assert_eq!(
        move_branch(&mut player, &mut enemy, reorder),
        Some(NodeId(2))
    );
    assert_eq!(player.nodes[0].children, vec![NodeId(2), NodeId(1)]);
    let reparent = BranchMove {
        node: NodeId(1),
        destination: Placement::Child {
            parent: NodeId(2),
            before: None,
        },
        ..reorder
    };
    assert_eq!(
        move_branch(&mut player, &mut enemy, reparent),
        Some(NodeId(1))
    );
    assert_eq!(player.nodes[2].children, vec![NodeId(1)]);
    assert_eq!(player.nodes[1].children, vec![NodeId(3)]);
    let transfer = BranchMove {
        to_player: false,
        destination: Placement::Child {
            parent: NodeId(0),
            before: None,
        },
        ..reparent
    };
    assert_eq!(
        move_branch(&mut player, &mut enemy, transfer),
        Some(NodeId(1))
    );
    assert_eq!(player.nodes.len(), 2);
    assert_eq!(player.nodes[0].children, vec![NodeId(1)]);
    assert!(player.nodes[1].children.is_empty());
    assert_eq!(enemy.nodes[1].children, vec![NodeId(2)]);
    assert!(matches!(enemy.nodes[1].continuation, Continuation::Never));
    assert!(matches!(
        enemy.nodes[2].action,
        Action::Damage { amount: 7 }
    ));
    assert_eq!(player.name, "player");
    assert_eq!(enemy.name, "enemy");
}

#[test]
fn inserting_above_preserves_siblings_and_can_replace_roots_without_cycles() {
    let mut player = CreatureTree {
        name: "player".into(),
        root: NodeId(0),
        nodes: vec![
            heart(10, &[1, 2]),
            node(Action::None, &[3]),
            node(Action::new_heal(2), &[]),
            node(Action::new_damage(4), &[]),
        ],
    };
    let mut enemy = CreatureTree {
        name: "enemy".into(),
        root: NodeId(0),
        nodes: vec![heart(10, &[1]), node(Action::new_damage(7), &[])],
    };
    let above = BranchMove {
        from_player: true,
        node: NodeId(2),
        to_player: true,
        destination: Placement::Above(NodeId(1)),
    };
    assert_eq!(move_branch(&mut player, &mut enemy, above), Some(NodeId(2)));
    assert_eq!(player.nodes[0].children, vec![NodeId(2)]);
    assert_eq!(player.nodes[2].children, vec![NodeId(1)]);
    assert_eq!(player.nodes[1].children, vec![NodeId(3)]);
    // A descendant leaf can become the new root after it is detached from its old parent.
    assert_eq!(
        move_branch(
            &mut player,
            &mut enemy,
            BranchMove {
                node: NodeId(3),
                destination: Placement::Above(NodeId(0)),
                ..above
            }
        ),
        Some(NodeId(3))
    );
    assert_eq!(player.root, NodeId(3));
    assert_eq!(player.nodes[3].children, vec![NodeId(0)]);
    assert!(player.nodes[1].children.is_empty());
    assert_eq!(player.branch_nodes(player.root).len(), 4);
    // Move that now-childless node across trees and make it the enemy's root.
    assert_eq!(
        move_branch(
            &mut player,
            &mut enemy,
            BranchMove {
                node: NodeId(1),
                to_player: false,
                destination: Placement::Above(NodeId(0)),
                ..above
            }
        ),
        Some(NodeId(2))
    );
    assert_eq!(enemy.root, NodeId(2));
    assert_eq!(enemy.nodes[2].children, vec![NodeId(0)]);
    assert_eq!(enemy.nodes[0].children, vec![NodeId(1)]);
    assert_eq!(
        player.root,
        NodeId(2),
        "source root is remapped after compaction"
    );
    assert_eq!(player.branch_nodes(player.root).len(), 3);
}

#[test]
fn invalid_branch_moves_do_not_mutate_either_tree() {
    let mut player = CreatureTree {
        name: "player".into(),
        root: NodeId(0),
        nodes: vec![heart(10, &[1]), node(Action::None, &[2]), heart(5, &[])],
    };
    let mut enemy = player.clone();
    let before = serde_json::to_value((&player, &enemy)).expect("snapshot");
    let movement = BranchMove {
        from_player: true,
        node: NodeId(1),
        to_player: true,
        destination: Placement::Child {
            parent: NodeId(0),
            before: None,
        },
    };
    for invalid in [
        BranchMove {
            destination: Placement::Above(NodeId(0)),
            ..movement
        }, // not a single node
        BranchMove {
            node: NodeId(2),
            destination: Placement::Above(NodeId(2)),
            ..movement
        },
        BranchMove {
            node: NodeId(0),
            to_player: false,
            ..movement
        },
        BranchMove {
            destination: Placement::Child {
                parent: NodeId(1),
                before: None,
            },
            ..movement
        },
        BranchMove {
            destination: Placement::Child {
                parent: NodeId(2),
                before: None,
            },
            ..movement
        },
        BranchMove {
            destination: Placement::Child {
                parent: NodeId(99),
                before: None,
            },
            ..movement
        },
        BranchMove {
            destination: Placement::Child {
                parent: NodeId(0),
                before: Some(NodeId(2)),
            },
            ..movement
        },
        BranchMove {
            destination: Placement::Child {
                parent: NodeId(0),
                before: Some(NodeId(1)),
            },
            ..movement
        },
    ] {
        assert_eq!(move_branch(&mut player, &mut enemy, invalid), None);
        assert_eq!(
            serde_json::to_value((&player, &enemy)).expect("snapshot"),
            before
        );
    }
}

#[test]
fn death_depends_on_potential_reachability() {
    let mut tree = CreatureTree {
        name: "test".into(),
        root: NodeId(0),
        nodes: vec![node(Action::None, &[1]), heart(5, &[])],
    };

    tree.nodes[0].continuation = Continuation::new_after(5);
    assert!(!tree.is_dead());

    tree.nodes[0].continuation = Continuation::Never;
    assert!(tree.is_dead());

    tree.nodes[0].action = Action::IsHeart {
        hp: 1,
        max_hp: Some(10),
    };
    assert!(!tree.is_dead());

    tree.nodes[0].action = Action::IsHeart {
        hp: 0,
        max_hp: Some(10),
    };
    tree.nodes[0].continuation = Continuation::Always;
    assert!(tree.is_dead());
}

#[test]
fn last_first_traversal_finishes_before_death_is_checked() {
    let mut root = node(Action::None, &[1]);
    root.continuation = Continuation::new_first(1);
    let mut world = World::new(
        CreatureTree {
            name: "test".into(),
            root: NodeId(0),
            nodes: vec![root, heart(5, &[2]), node(Action::new_damage(3), &[])],
        },
        CreatureTree {
            name: "test".into(),
            root: NodeId(0),
            nodes: vec![node(Action::new_full_heart(10), &[])],
        },
    );

    let mut rng = StdRng::seed_from_u64(1);
    let step = world.step_with_rng(&mut rng).expect("root visit");
    assert_eq!(step.node, NodeId(0));
    assert!(!step.turn_finished);
    assert_eq!(world.outcome(), None);
    assert_eq!(world.next_step_path(), [NodeId(0), NodeId(1)]);
    assert_eq!(hp(&world.enemy, 0), 10);

    // Completing a partially traversed turn must not restart the consumed First.
    world.turn_with_rng(&mut rng);

    assert_eq!(hp(&world.enemy, 0), 7);
    assert!(matches!(
        world.player.nodes[0].continuation,
        Continuation::Never
    ));
    assert_eq!(world.outcome(), Some(Outcome::PlayerLost));
}

#[test]
fn delayed_attack_starts_after_two_own_turns() {
    let mut gate = node(Action::None, &[2]);
    gate.continuation = Continuation::new_after(2);
    let mut world = World::new(
        CreatureTree {
            name: "test".into(),
            root: NodeId(0),
            nodes: vec![
                node(Action::new_full_heart(10), &[1]),
                gate,
                node(Action::new_damage(3), &[]),
            ],
        },
        CreatureTree {
            name: "test".into(),
            root: NodeId(0),
            nodes: vec![node(Action::new_full_heart(10), &[])],
        },
    );
    let mut rng = StdRng::seed_from_u64(1);

    for expected_hp in [10, 10, 7, 4] {
        world.turn_with_rng(&mut rng);
        assert_eq!(hp(&world.enemy, 0), expected_hp);
        world.turn_with_rng(&mut rng);
    }
}

#[test]
fn unlimited_healing_respects_ancestor_order_death_and_integer_capacity() {
    for (outer_hp, outer_max, inner_hp, inner_max, amount, expected_outer, expected_inner) in [
        (10, None, 4, Some(5), 8, 17, 5),
        (10, None, 9, Some(5), 8, 18, 9),
        (10, Some(20), 4, None, 8, 10, 12),
        (1, Some(10), u32::MAX - 1, None, 4, 4, u32::MAX),
        (10, None, 0, None, 8, 10, 0),
    ] {
        let player = CreatureTree {
            name: "healing".into(),
            root: NodeId(0),
            nodes: vec![
                node(
                    Action::IsHeart {
                        hp: outer_hp,
                        max_hp: outer_max,
                    },
                    &[1],
                ),
                node(
                    Action::IsHeart {
                        hp: inner_hp,
                        max_hp: inner_max,
                    },
                    &[2],
                ),
                node(Action::new_heal(amount), &[]),
            ],
        };
        let enemy = CreatureTree {
            name: "target".into(),
            root: NodeId(0),
            nodes: vec![heart(10, &[])],
        };
        let mut world = World::new(player, enemy);
        world.turn_with_rng(&mut StdRng::seed_from_u64(1));
        assert_eq!(hp(&world.player, 0), expected_outer);
        assert_eq!(hp(&world.player, 1), expected_inner);
    }
}

#[test]
fn healing_continues_after_enemy_dies_and_fills_nearest_heart_first() {
    let mut world = World::new(
        CreatureTree {
            name: "test".into(),
            root: NodeId(0),
            nodes: vec![
                heart(2, &[1]),
                heart(8, &[2, 3]),
                node(Action::new_damage(10), &[]),
                node(Action::new_heal(5), &[]),
            ],
        },
        CreatureTree {
            name: "test".into(),
            root: NodeId(0),
            nodes: vec![heart(3, &[])],
        },
    );
    let mut rng = StdRng::seed_from_u64(1);
    for id in [0, 1, 2] {
        let step = world.step_with_rng(&mut rng).expect("node visit");
        assert_eq!(step.node, NodeId(id));
        assert!(!step.turn_finished);
        assert_eq!(world.outcome(), None);
    }
    assert_eq!(hp(&world.enemy, 0), 0);
    assert_eq!(hp(&world.player, 0), 2);
    assert_eq!(hp(&world.player, 1), 8);

    // One step applies the entire heal, including overflow to the next ancestor.
    let step = world.step_with_rng(&mut rng).expect("healing visit");
    assert_eq!(step.path, [NodeId(0), NodeId(1), NodeId(3)]);
    assert!(step.turn_finished);
    assert!(world.step_with_rng(&mut rng).is_none());
    assert_eq!(hp(&world.player, 1), 10);
    assert_eq!(hp(&world.player, 0), 5);
    assert_eq!(world.outcome(), Some(Outcome::PlayerWon));
}

#[test]
fn player_attacks_hearts_below_a_non_heart_root() {
    for seed in 0..16 {
        let mut world = World::new(
            CreatureTree {
                name: "test".into(),
                root: NodeId(0),
                nodes: vec![
                    node(Action::new_full_heart(10), &[1]),
                    node(Action::new_damage(3), &[]),
                ],
            },
            CreatureTree {
                name: "test".into(),
                root: NodeId(0),
                nodes: vec![
                    node(Action::None, &[1, 2]),
                    node(Action::new_full_heart(3), &[]),
                    node(Action::new_full_heart(3), &[]),
                ],
            },
        );
        let mut rng = StdRng::seed_from_u64(seed);

        world.turn_with_rng(&mut rng);
        let hearts = [hp(&world.enemy, 1), hp(&world.enemy, 2)];
        assert!(hearts == [0, 3] || hearts == [3, 0]);
        assert_eq!(world.outcome(), None);

        world.turn_with_rng(&mut rng);
        world.turn_with_rng(&mut rng);
        assert_eq!([hp(&world.enemy, 1), hp(&world.enemy, 2)], [0, 0]);
        assert_eq!(world.outcome(), Some(Outcome::PlayerWon));
    }
}

#[test]
fn destroying_one_monster_stops_only_its_attack() {
    let mut world = World::new(
        CreatureTree {
            name: "test".into(),
            root: NodeId(0),
            nodes: vec![node(Action::new_full_heart(10), &[])],
        },
        CreatureTree {
            name: "test".into(),
            root: NodeId(0),
            nodes: vec![
                node(Action::None, &[1, 3]),
                heart(5, &[2]),
                node(Action::new_damage(2), &[]),
                heart(5, &[4]),
                node(Action::new_damage(3), &[]),
            ],
        },
    );
    world.next_turn_is_player = false;
    let mut rng = StdRng::seed_from_u64(1);

    world.turn_with_rng(&mut rng);
    assert_eq!(hp(&world.player, 0), 5);

    // Destroy this specific monster to check that its sibling still attacks.
    world.enemy.nodes[1].action = Action::IsHeart {
        hp: 0,
        max_hp: Some(10),
    };
    assert_eq!(world.outcome(), None);

    world.turn_with_rng(&mut rng);
    world.turn_with_rng(&mut rng);
    assert_eq!(hp(&world.player, 0), 2);
    assert_eq!(world.outcome(), None);
}

#[test]
fn shuffle_finishes_with_the_last_child_without_an_extra_step() {
    let mut root = heart(5, &[1, 2]);
    root.continuation = Continuation::Shuffle;
    let mut world = World::new(
        CreatureTree {
            name: "test".into(),
            root: NodeId(0),
            nodes: vec![
                root,
                node(Action::new_damage(3), &[]),
                node(Action::new_heal(1), &[]),
            ],
        },
        CreatureTree {
            name: "test".into(),
            root: NodeId(0),
            nodes: vec![heart(10, &[])],
        },
    );
    let mut rng = StdRng::seed_from_u64(1);
    for id in [0, 1] {
        let step = world.step_with_rng(&mut rng).expect("visit");
        assert_eq!(step.node, NodeId(id));
        assert!(!step.turn_finished);
        assert_eq!(world.player.nodes[0].children, [NodeId(1), NodeId(2)]);
        assert_eq!(hp(&world.player, 0), 5);
    }
    assert_eq!(hp(&world.enemy, 0), 7);

    let step = world.step_with_rng(&mut rng).expect("heal");
    assert_eq!(step.node, NodeId(2));
    assert!(step.turn_finished);
    assert_eq!(hp(&world.player, 0), 6);
    assert!(!world.next_turn_is_player);
    assert_eq!(world.next_step_path(), [NodeId(0)]);

    let step = world.step_with_rng(&mut rng).expect("enemy root");
    assert!(!step.is_player_turn);
    assert_eq!(step.node, NodeId(0));
}

#[test]
fn preview_skips_a_blocked_branch_even_when_its_delay_just_expired() {
    let mut gate = node(Action::None, &[2]);
    gate.continuation = Continuation::new_after(1);
    let mut world = World::new(
        CreatureTree {
            name: "test".into(),
            root: NodeId(0),
            nodes: vec![
                heart(10, &[1, 3]),
                gate,
                node(Action::new_damage(9), &[]),
                node(Action::new_damage(3), &[]),
            ],
        },
        CreatureTree {
            name: "test".into(),
            root: NodeId(0),
            nodes: vec![heart(3, &[])],
        },
    );
    let mut rng = StdRng::seed_from_u64(1);
    assert_eq!(world.next_step_path(), [NodeId(0)]);
    let _ = world.step_with_rng(&mut rng).expect("root");

    for _ in 0..3 {
        assert_eq!(world.next_step_path(), [NodeId(0), NodeId(1)]);
    }
    let step = world.step_with_rng(&mut rng).expect("gate");
    assert_eq!(step.node, NodeId(1));
    assert!(matches!(
        world.player.nodes[1].continuation,
        Continuation::Always
    ));
    assert_eq!(world.next_step_path(), [NodeId(0), NodeId(3)]);
    assert_eq!(hp(&world.enemy, 0), 3);

    let step = world.step_with_rng(&mut rng).expect("attack");
    assert_eq!(step.node, NodeId(3));
    assert!(step.turn_finished);
    assert!(world.next_step_path().is_empty());
    assert_eq!(world.outcome(), Some(Outcome::PlayerWon));
}
