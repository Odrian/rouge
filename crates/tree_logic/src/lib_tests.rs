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
    node(Action::IsHeart { hp, max_hp: 10 }, children)
}

fn hp(tree: &CreatureTree, index: usize) -> u32 {
    match tree.nodes[index].action {
        Action::IsHeart { hp, .. } => hp,
        _ => panic!("expected heart"),
    }
}

#[test]
fn death_depends_on_potential_reachability() {
    let mut tree = CreatureTree {
        root: NodeId(0),
        nodes: vec![node(Action::None, &[1]), heart(5, &[])],
    };

    tree.nodes[0].continuation = Continuation::new_after(5);
    assert!(!tree.is_dead());

    tree.nodes[0].continuation = Continuation::Never;
    assert!(tree.is_dead());

    tree.nodes[0].action = Action::IsHeart { hp: 1, max_hp: 10 };
    assert!(!tree.is_dead());

    tree.nodes[0].action = Action::IsHeart { hp: 0, max_hp: 10 };
    tree.nodes[0].continuation = Continuation::Always;
    assert!(tree.is_dead());
}

#[test]
fn last_first_traversal_finishes_before_death_is_checked() {
    let mut root = node(Action::None, &[1]);
    root.continuation = Continuation::new_first(1);
    let mut world = World {
        player: CreatureTree {
            root: NodeId(0),
            nodes: vec![root, heart(5, &[2]), node(Action::new_damage(3), &[])],
        },
        enemy: CreatureTree {
            root: NodeId(0),
            nodes: vec![node(Action::new_full_heart(10), &[])],
        },
        next_turn_is_player: true,
    };

    world.turn_with_rng(&mut StdRng::seed_from_u64(1));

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
    let mut world = World {
        player: CreatureTree {
            root: NodeId(0),
            nodes: vec![
                node(Action::new_full_heart(10), &[1]),
                gate,
                node(Action::new_damage(3), &[]),
            ],
        },
        enemy: CreatureTree {
            root: NodeId(0),
            nodes: vec![node(Action::new_full_heart(10), &[])],
        },
        next_turn_is_player: true,
    };
    let mut rng = StdRng::seed_from_u64(1);

    for expected_hp in [10, 10, 7, 4] {
        world.turn_with_rng(&mut rng);
        assert_eq!(hp(&world.enemy, 0), expected_hp);
        world.turn_with_rng(&mut rng);
    }
}

#[test]
fn healing_continues_after_enemy_dies_and_fills_nearest_heart_first() {
    let mut world = World {
        player: CreatureTree {
            root: NodeId(0),
            nodes: vec![
                heart(2, &[1]),
                heart(8, &[2, 3]),
                node(Action::new_damage(10), &[]),
                node(Action::new_heal(5), &[]),
            ],
        },
        enemy: CreatureTree {
            root: NodeId(0),
            nodes: vec![heart(3, &[])],
        },
        next_turn_is_player: true,
    };
    world.turn_with_rng(&mut StdRng::seed_from_u64(1));
    assert_eq!(hp(&world.player, 1), 10);
    assert_eq!(hp(&world.player, 0), 5);
    assert_eq!(world.outcome(), Some(Outcome::PlayerWon));
}

#[test]
fn player_attacks_hearts_below_a_non_heart_root() {
    for seed in 0..16 {
        let mut world = World {
            player: CreatureTree {
                root: NodeId(0),
                nodes: vec![
                    node(Action::new_full_heart(10), &[1]),
                    node(Action::new_damage(3), &[]),
                ],
            },
            enemy: CreatureTree {
                root: NodeId(0),
                nodes: vec![
                    node(Action::None, &[1, 2]),
                    node(Action::new_full_heart(3), &[]),
                    node(Action::new_full_heart(3), &[]),
                ],
            },
            next_turn_is_player: true,
        };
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
    let mut world = World {
        player: CreatureTree {
            root: NodeId(0),
            nodes: vec![node(Action::new_full_heart(10), &[])],
        },
        enemy: CreatureTree {
            root: NodeId(0),
            nodes: vec![
                node(Action::None, &[1, 3]),
                heart(5, &[2]),
                node(Action::new_damage(2), &[]),
                heart(5, &[4]),
                node(Action::new_damage(3), &[]),
            ],
        },
        next_turn_is_player: false,
    };
    let mut rng = StdRng::seed_from_u64(1);

    world.turn_with_rng(&mut rng);
    assert_eq!(hp(&world.player, 0), 5);

    // Destroy this specific monster to check that its sibling still attacks.
    world.enemy.nodes[1].action = Action::IsHeart { hp: 0, max_hp: 10 };
    assert_eq!(world.outcome(), None);

    world.turn_with_rng(&mut rng);
    world.turn_with_rng(&mut rng);
    assert_eq!(hp(&world.player, 0), 2);
    assert_eq!(world.outcome(), None);
}
