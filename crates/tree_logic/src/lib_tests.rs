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

    tree.nodes[0].continuation = Continuation::After { remaining: 5 };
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
    root.continuation = Continuation::First { remaining: 1 };
    let mut world = World {
        player: CreatureTree {
            root: NodeId(0),
            nodes: vec![
                root,
                heart(5, &[2]),
                node(Action::Damage { amount: 3 }, &[]),
            ],
        },
        enemy: CreatureTree {
            root: NodeId(0),
            nodes: vec![heart(10, &[])],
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
fn continuation_boundaries() {
    let mut after = Continuation::After { remaining: 2 };
    assert!(!after.allow_children());
    assert!(!after.allow_children());
    assert!(matches!(after, Continuation::Always));
    assert!(after.allow_children());

    let mut first = Continuation::First { remaining: 1 };
    assert!(first.allow_children());
    assert!(matches!(first, Continuation::Never));
    assert!(!first.allow_children());
}

#[test]
fn healing_continues_after_enemy_dies_and_fills_nearest_heart_first() {
    let mut world = World {
        player: CreatureTree {
            root: NodeId(0),
            nodes: vec![
                heart(2, &[1]),
                heart(8, &[2, 3]),
                node(Action::Damage { amount: 10 }, &[]),
                node(Action::HealSelf { amount: 5 }, &[]),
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
fn dead_heart_blocks_execution_and_target_search() {
    let mut tree = CreatureTree {
        root: NodeId(0),
        nodes: vec![
            heart(0, &[1]),
            heart(5, &[2]),
            node(Action::Damage { amount: 10 }, &[]),
        ],
    };
    let mut enemy = CreatureTree {
        root: NodeId(0),
        nodes: vec![heart(10, &[])],
    };
    let mut rng = StdRng::seed_from_u64(1);
    assert_eq!(tree.find_heart(tree.root), None);
    assert_eq!(tree.find_random_heart(tree.root, &mut rng), None);
    Context {
        is_player_turn: true,
        creature_playing: &mut tree,
        enemy_creature: &mut enemy,
    }
    .run_tree(&mut rng);
    assert_eq!(hp(&enemy, 0), 10);
}
