use tree_logic::{Action, Continuation, CreatureTree, Node, NodeId, World};

// Keep the first scenario in code; no editor or separate file format is needed yet.
pub fn world() -> World {
    World::new(
        CreatureTree {
            name: "Demo Player".into(),
            root: NodeId(0),
            nodes: vec![
                node(Action::new_full_heart(30), Continuation::Always, &[1, 2, 4]),
                node(Action::new_damage(4), Continuation::Always, &[]),
                node(Action::None, Continuation::new_after(2), &[3]),
                node(Action::new_damage(7), Continuation::Always, &[]),
                node(Action::None, Continuation::new_first(4), &[5]),
                node(Action::new_heal(3), Continuation::Always, &[]),
            ],
        },
        CreatureTree {
            name: "Demo Enemy".into(),
            root: NodeId(0),
            nodes: vec![
                node(Action::None, Continuation::Shuffle, &[1, 3]),
                node(Action::new_full_heart(14), Continuation::Always, &[2]),
                node(Action::new_damage(3), Continuation::Always, &[]),
                node(Action::new_full_heart(18), Continuation::Always, &[4, 5]),
                node(Action::new_damage(2), Continuation::Always, &[]),
                node(Action::None, Continuation::new_after(1), &[6]),
                node(Action::new_heal(2), Continuation::Always, &[]),
            ],
        },
    )
}

fn node(action: Action, continuation: Continuation, children: &[usize]) -> Node {
    Node {
        action,
        continuation,
        children: children.iter().copied().map(NodeId).collect(),
    }
}
