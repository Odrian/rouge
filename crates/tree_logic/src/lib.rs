pub mod storage;

use core::num::NonZeroU32;
use rand::{Rng, seq::SliceRandom as _};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeId(pub usize);

#[derive(Clone, Serialize, Deserialize)]
pub struct Node {
    pub action: Action,
    pub continuation: Continuation,
    pub children: Vec<NodeId>,
}

impl Node {
    /// Whether the next visit will enter this node's children, ignoring its ancestors.
    /// This does not execute the action or consume continuation counters.
    #[must_use]
    pub fn will_visit_children(&self) -> bool {
        !matches!(self.action, Action::IsHeart { hp: 0, .. }) && self.continuation.does_pass()
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub enum Action {
    /// `None` removes the healing cap; HP is still stored as a `u32`.
    IsHeart {
        hp: u32,
        max_hp: Option<u32>,
    },
    None,
    Damage {
        amount: u32,
    },
    HealSelf {
        amount: u32,
    },
}

impl Action {
    #[must_use]
    pub fn new_full_heart(hp: u32) -> Self {
        Self::IsHeart {
            hp,
            max_hp: Some(hp),
        }
    }
    #[must_use]
    pub fn new_damage(amount: u32) -> Self {
        Self::Damage { amount }
    }
    #[must_use]
    pub fn new_heal(amount: u32) -> Self {
        Self::HealSelf { amount }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub enum Continuation {
    Always,
    Never,
    After { remaining: NonZeroU32 },
    First { remaining: NonZeroU32 },
    Period { remaining: u32, period: NonZeroU32 },
    Shuffle,
}

impl Continuation {
    #[must_use]
    pub fn new_after(n: u32) -> Self {
        match NonZeroU32::new(n) {
            Some(remaining) => Self::After { remaining },
            None => Self::Always,
        }
    }
    #[must_use]
    pub fn new_first(n: u32) -> Self {
        match NonZeroU32::new(n) {
            Some(remaining) => Self::First { remaining },
            None => Self::Never,
        }
    }
    /// Allow children after `delay` blocked visits, then once every `period` visits.
    /// A zero period is clamped to one; blocked ancestors do not advance this counter.
    #[must_use]
    pub fn new_period(delay: u32, period: u32) -> Self {
        Self::Period {
            remaining: delay,
            period: NonZeroU32::new(period).unwrap_or(NonZeroU32::MIN),
        }
    }

    #[expect(clippy::match_same_arms)]
    fn does_pass(self) -> bool {
        match self {
            Self::Always | Self::Shuffle => true,
            Self::Never => false,
            Self::After { .. } => false,
            Self::First { .. } => true,
            Self::Period { remaining, .. } => remaining == 0,
        }
    }
    fn try_to_pass(&mut self) -> bool {
        match self {
            Self::Always | Self::Shuffle => true,
            Self::Never => false,
            Self::After { remaining } => {
                *self = Self::new_after(remaining.get().saturating_sub(1));
                false
            }
            Self::First { remaining } => {
                *self = Self::new_first(remaining.get().saturating_sub(1));
                true
            }
            Self::Period { remaining, period } => {
                if *remaining == 0 {
                    *remaining = period.get() - 1;
                    true
                } else {
                    *remaining -= 1;
                    false
                }
            }
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct CreatureTree {
    pub name: String,
    pub root: NodeId,
    pub nodes: Vec<Node>,
}

impl CreatureTree {
    /// All nodes in a branch, including blocked descendants, in node-index order.
    #[must_use]
    pub fn branch_nodes(&self, root: NodeId) -> Vec<NodeId> {
        let mut included = vec![false; self.nodes.len()];
        let mut pending = vec![root];
        while let Some(id) = pending.pop() {
            included[id.0] = true;
            pending.extend_from_slice(&self.nodes[id.0].children);
        }
        included
            .into_iter()
            .enumerate()
            .filter_map(|(index, included)| included.then_some(NodeId(index)))
            .collect()
    }

    /// Deletes the selected branches, including descendants blocked by continuations.
    /// The tree root is never deleted; repeated and overlapping selections are supported.
    ///
    /// Compacts `nodes` and remaps the root and child links. Previously stored `NodeId`s
    /// may become invalid. When editing a tree in a `World`, only call between turns.
    pub fn delete_branches(&mut self, roots: &[NodeId]) {
        let mut removed = vec![false; self.nodes.len()];
        let mut stack: Vec<_> = roots
            .iter()
            .copied()
            .filter(|id| *id != self.root)
            .collect();
        while let Some(id) = stack.pop() {
            if removed[id.0] {
                continue;
            }
            removed[id.0] = true;
            stack.extend_from_slice(&self.nodes[id.0].children);
        }

        let mut remap = vec![None; self.nodes.len()];
        let mut next = 0;
        for (index, removed) in removed.into_iter().enumerate() {
            if !removed {
                remap[index] = Some(NodeId(next));
                next += 1;
            }
        }
        self.root = remap[self.root.0].expect("root cannot be deleted");
        self.nodes = core::mem::take(&mut self.nodes)
            .into_iter()
            .enumerate()
            .filter_map(|(index, mut node)| {
                remap[index]?;
                node.children = node
                    .children
                    .into_iter()
                    .filter_map(|id| remap[id.0])
                    .collect();
                Some(node)
            })
            .collect();
    }

    fn is_dead(&self) -> bool {
        self.find_heart(self.root).is_none()
    }
    fn find_heart(&self, id: NodeId) -> Option<NodeId> {
        let node = &self.nodes[id.0];
        match &node.action {
            Action::IsHeart { hp, .. } if *hp == 0 => return None,
            Action::IsHeart { .. } => return Some(id),
            _ => {}
        }
        #[expect(clippy::single_match)]
        match &node.continuation {
            Continuation::Never => return None,
            _ => {}
        }

        node.children
            .iter()
            .find_map(|&child| self.find_heart(child))
    }
    fn find_random_heart(&self, id: NodeId, rng: &mut impl Rng) -> Option<NodeId> {
        let node = &self.nodes[id.0];
        match &node.action {
            Action::IsHeart { hp, .. } if *hp == 0 => return None,
            Action::IsHeart { .. } => return Some(id),
            _ => {}
        }
        #[expect(clippy::single_match)]
        match &node.continuation {
            Continuation::Never => return None,
            _ => {}
        }

        let mut children = node.children.clone();
        children.shuffle(rng);
        children
            .into_iter()
            .find_map(|child| self.find_random_heart(child, rng))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    Child {
        parent: NodeId,
        before: Option<NodeId>,
    },
    Above(NodeId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BranchMove {
    pub from_player: bool,
    pub node: NodeId,
    pub to_player: bool,
    pub destination: Placement,
}

/// Move a whole branch between turns. Only childless nodes can be inserted above a node.
/// Invalid destinations leave both trees unchanged. Cross-tree moves compact the source
/// and append nodes to the destination, so IDs can change. Returns the moved root's ID.
/// Node-index order keeps remapping independent of combat shuffles.
pub fn move_branch(
    player: &mut CreatureTree,
    enemy: &mut CreatureTree,
    movement: BranchMove,
) -> Option<NodeId> {
    let trees = [player, enemy];
    let from = usize::from(!movement.from_player);
    let to = usize::from(!movement.to_player);
    let node = movement.node;
    let target = match movement.destination {
        Placement::Child { parent, .. } | Placement::Above(parent) => parent,
    };
    if node == trees[from].root
        || node.0 >= trees[from].nodes.len()
        || target.0 >= trees[to].nodes.len()
    {
        return None;
    }
    let branch = trees[from].branch_nodes(node);
    if from == to && branch.contains(&target) {
        return None;
    }
    let target_parent = match movement.destination {
        Placement::Child { parent, before } => {
            if let Some(before) = before
                && ((from == to && before == node)
                    || !trees[to].nodes[parent.0].children.contains(&before))
            {
                return None;
            }
            None
        }
        Placement::Above(target) => {
            if !trees[from].nodes[node.0].children.is_empty() {
                return None;
            }
            if target == trees[to].root {
                None
            } else {
                Some(
                    trees[to]
                        .nodes
                        .iter()
                        .position(|parent| parent.children.contains(&target))?,
                )
            }
        }
    };
    let old_parent = trees[from]
        .nodes
        .iter()
        .position(|parent| parent.children.contains(&node))?;
    let moved = if from == to {
        trees[from].nodes[old_parent]
            .children
            .retain(|child| *child != node);
        node
    } else {
        let mut remap = vec![None; trees[from].nodes.len()];
        let offset = trees[to].nodes.len();
        for (index, id) in branch.iter().enumerate() {
            remap[id.0] = Some(NodeId(offset + index));
        }
        let copied: Vec<_> = branch
            .iter()
            .map(|id| {
                let mut node = trees[from].nodes[id.0].clone();
                for child in &mut node.children {
                    *child = remap[child.0].expect("all descendants are included");
                }
                node
            })
            .collect();
        trees[to].nodes.extend(copied);
        trees[from].delete_branches(&[node]);
        remap[node.0]?
    };
    let tree = &mut *trees[to];
    match movement.destination {
        Placement::Child { parent, before } => {
            let children = &mut tree.nodes[parent.0].children;
            let index = before
                .and_then(|before| children.iter().position(|child| *child == before))
                .unwrap_or(children.len());
            children.insert(index, moved);
        }
        Placement::Above(target) => {
            if let Some(parent) = target_parent {
                let slot = tree.nodes[parent]
                    .children
                    .iter_mut()
                    .find(|child| **child == target)
                    .expect("target remains attached");
                *slot = moved;
            } else {
                tree.root = moved;
            }
            tree.nodes[moved.0].children.push(target);
        }
    }
    Some(moved)
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    PlayerWon,
    PlayerLost,
}

#[derive(Debug)]
pub struct Step {
    pub is_player_turn: bool,
    pub node: NodeId,
    pub path: Vec<NodeId>,
    pub turn_finished: bool,
}

pub struct World {
    pub player: CreatureTree,
    pub enemy: CreatureTree,
    pub next_turn_is_player: bool,
    stack: Vec<Frame>,
}

impl World {
    #[must_use]
    pub fn new(player: CreatureTree, enemy: CreatureTree) -> Self {
        Self {
            player,
            enemy,
            next_turn_is_player: true,
            stack: Vec::new(),
        }
    }

    #[must_use]
    pub fn outcome(&self) -> Option<Outcome> {
        if !self.stack.is_empty() {
            return None;
        }

        if self.player.is_dead() {
            Some(Outcome::PlayerLost)
        } else if self.enemy.is_dead() {
            Some(Outcome::PlayerWon)
        } else {
            None
        }
    }

    #[must_use]
    pub fn turn_in_progress(&self) -> bool {
        !self.stack.is_empty()
    }

    /// Path to the node that the next step will execute; empty after the battle ends.
    /// Reading the preview does not execute nodes, consume counters, or use randomness.
    #[must_use]
    pub fn next_step_path(&self) -> Vec<NodeId> {
        if self.outcome().is_some() {
            return Vec::new();
        }
        let tree = if self.next_turn_is_player {
            &self.player
        } else {
            &self.enemy
        };
        let mut path: Vec<_> = self.stack.iter().map(|frame| frame.node).collect();
        if let Some(frame) = self.stack.last() {
            if frame.entered {
                path.push(tree.nodes[frame.node.0].children[frame.next_child]);
            }
        } else {
            path.push(tree.root);
        }
        path
    }

    /// Complete the current turn, or execute one full turn if none is in progress.
    pub fn turn_with_rng(&mut self, rng: &mut impl Rng) {
        while let Some(step) = self.step_with_rng(rng) {
            if step.turn_finished {
                break;
            }
        }
    }

    /// Execute one complete node visit. The RNG must be retained
    /// between calls for a reproducible battle. Outcome is deferred until the turn ends.
    pub fn step_with_rng(&mut self, rng: &mut impl Rng) -> Option<Step> {
        if self.stack.is_empty() {
            if self.outcome().is_some() {
                return None;
            }
            let root = if self.next_turn_is_player {
                self.player.root
            } else {
                self.enemy.root
            };
            self.stack.push(Frame::new(root));
        }

        let (creature_playing, enemy_creature) = if self.next_turn_is_player {
            (&mut self.player, &mut self.enemy)
        } else {
            (&mut self.enemy, &mut self.player)
        };
        let step = Context {
            is_player_turn: self.next_turn_is_player,
            enemy_creature,
            creature_playing,
        }
        .step_tree(&mut self.stack, rng)?;

        if step.turn_finished && self.outcome().is_none() {
            self.next_turn_is_player = !self.next_turn_is_player;
        }
        Some(step)
    }
}

pub struct Context<'a> {
    pub is_player_turn: bool,
    pub enemy_creature: &'a mut CreatureTree,
    pub creature_playing: &'a mut CreatureTree,
}

impl Context<'_> {
    // Requires a valid tree: in-bounds indices, no cycles or shared children,
    // and every node reachable from the root.
    pub fn run_tree(&mut self, rng: &mut impl Rng) {
        if self.creature_playing.is_dead() {
            return;
        }

        let mut stack = vec![Frame::new(self.creature_playing.root)];
        while self.step_tree(&mut stack, rng).is_some() {}
    }

    fn step_tree(&mut self, stack: &mut Vec<Frame>, rng: &mut impl Rng) -> Option<Step> {
        while let Some(frame) = stack.last() {
            let id = frame.node;
            let index = stack.len() - 1;

            if frame.entered {
                // Exhausted frames are removed after each visit.
                let child = self.creature_playing.nodes[id.0].children[frame.next_child];
                stack[index].next_child += 1;
                stack.push(Frame::new(child));
                continue;
            }

            let path = stack.iter().map(|frame| frame.node).collect();
            stack[index].entered = true;
            self.execute_action(id, stack, rng);

            let node = &mut self.creature_playing.nodes[id.0];
            if matches!(node.action, Action::IsHeart { hp: 0, .. })
                || !node.continuation.try_to_pass()
            {
                stack.pop();
            }

            // A consumed First is now Never, but its already-admitted children must still run.
            // Only stack progress, not the mutated continuation, decides when a frame ends.
            while let Some(frame) = stack.last() {
                let node = &mut self.creature_playing.nodes[frame.node.0];
                if !frame.entered || frame.next_child < node.children.len() {
                    break;
                }
                if matches!(node.continuation, Continuation::Shuffle) {
                    node.children.shuffle(rng);
                }
                stack.pop();
            }

            return Some(Step {
                is_player_turn: self.is_player_turn,
                node: id,
                path,
                turn_finished: stack.is_empty(),
            });
        }
        None
    }

    fn execute_action(&mut self, id: NodeId, stack: &[Frame], rng: &mut impl Rng) {
        match self.creature_playing.nodes[id.0].action {
            Action::None | Action::IsHeart { .. } => {}
            Action::Damage { amount } => {
                let target = self
                    .enemy_creature
                    .find_random_heart(self.enemy_creature.root, rng);

                if let Some(target) = target
                    && let Action::IsHeart { hp, .. } =
                        &mut self.enemy_creature.nodes[target.0].action
                {
                    *hp = hp.saturating_sub(amount);
                }
            }
            Action::HealSelf { amount } => {
                let mut remaining = amount;
                for frame in stack.iter().rev().skip(1) {
                    if let Action::IsHeart { hp, max_hp } =
                        &mut self.creature_playing.nodes[frame.node.0].action
                        && *hp > 0
                    {
                        let restored =
                            remaining.min(max_hp.unwrap_or(u32::MAX).saturating_sub(*hp));
                        *hp += restored;
                        remaining -= restored;
                    }
                    if remaining == 0 {
                        break;
                    }
                }
            }
        }
    }
}

struct Frame {
    node: NodeId,
    entered: bool,
    next_child: usize,
}

impl Frame {
    fn new(node: NodeId) -> Self {
        Self {
            node,
            entered: false,
            next_child: 0,
        }
    }
}

#[cfg(test)]
mod lib_tests;
