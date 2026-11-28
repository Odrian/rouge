use core::num::NonZeroU32;
use rand::{Rng, seq::SliceRandom as _};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NodeId(pub usize);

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

#[derive(Clone, Copy)]
pub enum Action {
    IsHeart { hp: u32, max_hp: u32 },
    None,
    Damage { amount: u32 },
    HealSelf { amount: u32 },
}

impl Action {
    pub fn new_full_heart(hp: u32) -> Self {
        Self::IsHeart { hp, max_hp: hp }
    }
    pub fn new_damage(amount: u32) -> Self {
        Self::Damage { amount }
    }
    pub fn new_heal(amount: u32) -> Self {
        Self::HealSelf { amount }
    }
}

#[derive(Clone, Copy)]
pub enum Continuation {
    Always,
    Never,
    After { remaining: NonZeroU32 },
    First { remaining: NonZeroU32 },
    Shuffle,
}

impl Continuation {
    pub fn new_after(n: u32) -> Self {
        match NonZeroU32::new(n) {
            Some(remaining) => Self::After { remaining },
            None => Self::Always,
        }
    }
    pub fn new_first(n: u32) -> Self {
        match NonZeroU32::new(n) {
            Some(remaining) => Self::First { remaining },
            None => Self::Never,
        }
    }
    fn does_pass(&self) -> bool {
        match self {
            Self::Always | Self::Shuffle => true,
            Self::Never => false,
            Self::After { .. } => false,
            Self::First { .. } => true,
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
        }
    }
}

pub struct CreatureTree {
    pub root: NodeId,
    pub nodes: Vec<Node>,
}

impl CreatureTree {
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

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    PlayerWon,
    PlayerLost,
}

pub struct World {
    pub player: CreatureTree,
    pub enemy: CreatureTree,
    pub next_turn_is_player: bool,
}

impl World {
    #[must_use]
    pub fn outcome(&self) -> Option<Outcome> {
        if self.player.is_dead() {
            Some(Outcome::PlayerLost)
        } else if self.enemy.is_dead() {
            Some(Outcome::PlayerWon)
        } else {
            None
        }
    }

    /// The supplied generator allows reproducible battles.
    pub fn turn_with_rng(&mut self, rng: &mut impl Rng) {
        if self.outcome().is_some() {
            return;
        }

        let (creature_playing, enemy_creature) = if self.next_turn_is_player {
            (&mut self.player, &mut self.enemy)
        } else {
            (&mut self.enemy, &mut self.player)
        };

        let mut context = Context {
            is_player_turn: self.next_turn_is_player,
            enemy_creature,
            creature_playing,
        };
        context.run_tree(rng);

        if self.outcome().is_none() {
            self.next_turn_is_player = !self.next_turn_is_player;
        }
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

        // First may become Never while its final traversal is still in progress.
        // Current actions cannot kill the owner; check the outcome after traversal.
        while !stack.is_empty() {
            let index = stack.len() - 1;
            let id = stack[index].node;

            if !stack[index].entered {
                stack[index].entered = true;
                self.execute_action(id, &stack, rng);

                let node = &mut self.creature_playing.nodes[id.0];
                if matches!(node.action, Action::IsHeart { hp: 0, .. })
                    || !node.continuation.try_to_pass()
                {
                    stack.pop();
                    continue;
                }
            }

            let node = &mut self.creature_playing.nodes[id.0];
            if let Some(&child) = node.children.get(stack[index].next_child) {
                stack[index].next_child += 1;
                stack.push(Frame::new(child));
            } else {
                if matches!(node.continuation, Continuation::Shuffle) {
                    node.children.shuffle(rng);
                }
                stack.pop();
            }
        }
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
                        let restored = remaining.min(max_hp.saturating_sub(*hp));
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
