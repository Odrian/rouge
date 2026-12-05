use crate::node_editor::{self, Edit};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use tree_logic::{
    Action, BranchMove, Continuation, CreatureTree, Node, NodeId, Placement, move_branch,
};

#[derive(Default)]
pub struct Response {
    pub edits: Vec<Edit>,
    pub picked_up: Option<NodeId>,
}

pub struct Moving {
    pub from_player: bool,
    pub node: NodeId,
    pub target: Option<BranchMove>,
    pub pointer: Option<Pos2>,
}

const CARD_SIZE: Vec2 = Vec2::new(156.0, 132.0);
const GAP: Vec2 = Vec2::new(20.0, 60.0);
const PADDING: f32 = 16.0;

struct Layout {
    rects: Vec<Rect>,
    reachable: Vec<bool>,
    size: Vec2,
}

pub fn show(
    ui: &mut egui::Ui,
    id: &str,
    tree: &CreatureTree,
    next_path: &[NodeId],
    editable: bool,
    outline: Option<NodeId>,
) -> Response {
    let mut response = Response::default();
    let size = ui.available_size().max(Vec2::ZERO);
    let (canvas, _) = ui.allocate_exact_size(size, Sense::hover());
    let (mut layout, zoom) = fitted_layout(tree, canvas);
    for node in next_path {
        layout.reachable[node.0] = true;
    }
    if zoom <= 0.0 {
        return response;
    }
    let painter = ui.painter().clone();

    for (index, node) in tree.nodes.iter().enumerate() {
        let parent = layout.rects[index];
        for child in &node.children {
            let child_rect = layout.rects[child.0];
            let on_path = next_path
                .windows(2)
                .any(|pair| pair == [NodeId(index), *child]);
            let color = if on_path {
                Color32::from_rgb(255, 220, 120)
            } else if layout.reachable[child.0] {
                Color32::from_rgb(120, 150, 180)
            } else {
                Color32::from_gray(65)
            };
            painter.line_segment(
                [parent.center_bottom(), child_rect.center_top()],
                Stroke::new(2.0 * zoom, color),
            );
        }
    }

    for (index, node) in tree.nodes.iter().enumerate() {
        let text_color = paint_node(
            &painter,
            node,
            layout.rects[index],
            layout.reachable[index],
            zoom,
            editable,
        );
        if editable {
            ui.scope_builder(
                egui::UiBuilder::new()
                    .id_salt((id, index))
                    .max_rect(layout.rects[index]),
                |ui| {
                    response.edits.extend(node_editor::show(
                        ui,
                        node,
                        NodeId(index),
                        layout.rects[index],
                        zoom,
                        text_color,
                        NodeId(index) != tree.root,
                    ));
                },
            );
        }
        if editable && NodeId(index) != tree.root {
            let corner = Rect::from_min_size(
                layout.rects[index].min + Vec2::splat(4.0 * zoom),
                Vec2::splat(24.0 * zoom),
            );
            painter.add(egui::Shape::convex_polygon(
                vec![corner.left_top(), corner.right_top(), corner.left_bottom()],
                Color32::from_rgb(80, 160, 210),
                Stroke::NONE,
            ));
            if ui
                .interact(
                    corner,
                    ui.scope_id().with((id, "move", index)),
                    Sense::click(),
                )
                .on_hover_text("Move subtree")
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                response.picked_up = Some(NodeId(index));
            }
        }
        if outline == Some(NodeId(index)) {
            painter.rect_stroke(
                layout.rects[index].expand(3.0 * zoom),
                10.0 * zoom,
                Stroke::new(3.0 * zoom, Color32::from_rgb(80, 200, 230)),
                StrokeKind::Outside,
            );
        }
        if next_path.last() == Some(&NodeId(index)) {
            painter.rect_stroke(
                layout.rects[index].expand(3.0 * zoom),
                10.0 * zoom,
                Stroke::new(2.5 * zoom, Color32::from_rgb(255, 220, 120)),
                StrokeKind::Outside,
            );
        }
    }
    response
}

fn fitted_layout(tree: &CreatureTree, canvas: Rect) -> (Layout, f32) {
    let mut layout = layout(tree);
    let zoom = (canvas.width() / layout.size.x)
        .min(canvas.height() / layout.size.y)
        .clamp(0.0, 1.0);
    let origin = canvas.min + egui::vec2(layout.size.x.mul_add(-zoom, canvas.width()) / 2.0, 0.0);
    for rect in &mut layout.rects {
        *rect = Rect::from_min_max(
            origin + rect.min.to_vec2() * zoom,
            origin + rect.max.to_vec2() * zoom,
        );
    }
    (layout, zoom)
}

fn move_preview(
    player: &CreatureTree,
    enemy: &CreatureTree,
    target: Option<BranchMove>,
) -> ([CreatureTree; 2], Option<NodeId>) {
    let mut player = player.clone();
    let mut enemy = enemy.clone();
    let moved = target.and_then(|target| move_branch(&mut player, &mut enemy, target));
    ([player, enemy], moved)
}

/// Hit-test the last displayed preview, then render the proposed structure without editing it.
/// Keeping a destination until the pointer moves prevents layout/auto-fit feedback flicker.
pub fn show_moving(
    columns: &mut [egui::Ui],
    player: &CreatureTree,
    enemy: &CreatureTree,
    moving: &mut Moving,
) {
    let originals = [player, enemy];
    let from = usize::from(!moving.from_player);
    let branch = originals[from].branch_nodes(moving.node);
    let previous = moving.target;
    let (mut trees, mut moved) = move_preview(player, enemy, previous);
    let pointer = columns[0].input(|input| input.pointer.hover_pos());
    if pointer != moving.pointer {
        moving.pointer = pointer;
        let mut target = None;
        if let Some(pointer) = pointer {
            for side in 0..2 {
                let canvas = columns[side].available_rect_before_wrap();
                if !canvas.contains(pointer) {
                    continue;
                }
                let (layout, zoom) = fitted_layout(&trees[side], canvas);
                if zoom <= 0.0 {
                    continue;
                }
                let removed = side == from
                    && previous.is_some_and(|target| target.from_player != target.to_player);
                let mut ids: Vec<_> = (0..originals[side].nodes.len())
                    .map(NodeId)
                    .filter(|id| !removed || !branch.contains(id))
                    .map(|id| {
                        if side == from && branch.contains(&id) {
                            None
                        } else {
                            Some(id)
                        }
                    })
                    .collect();
                ids.resize(trees[side].nodes.len(), None);
                if layout
                    .rects
                    .iter()
                    .enumerate()
                    .any(|(index, rect)| ids[index].is_none() && rect.contains(pointer))
                {
                    target = previous;
                } else if let Some(destination) = drop_target(
                    &trees[side],
                    &layout.rects,
                    &ids,
                    pointer,
                    branch.len() == 1,
                ) {
                    target = Some(BranchMove {
                        from_player: moving.from_player,
                        node: moving.node,
                        to_player: side == 0,
                        destination,
                    });
                }
            }
        }
        moving.target = target;
        if target != previous {
            (trees, moved) = move_preview(player, enemy, target);
            if moved.is_none() {
                moving.target = None;
            }
        }
    }
    columns[0]
        .ctx()
        .set_cursor_icon(if moving.target.is_some() {
            egui::CursorIcon::Grabbing
        } else {
            egui::CursorIcon::NotAllowed
        });
    for side in 0..2 {
        let outline = moving
            .target
            .filter(|target| target.to_player == (side == 0))
            .and(moved);
        let canvas = columns[side].available_rect_before_wrap();
        let _ = show(
            &mut columns[side],
            if side == 0 { "player" } else { "enemy" },
            &trees[side],
            &[],
            false,
            outline,
        );
        if let Some(moved) = outline
            && let Some(target) = moving.target
        {
            let (layout, _) = fitted_layout(&trees[side], canvas);
            paint_drop_zone(
                &columns[side],
                &trees[side],
                &layout.rects,
                target.destination,
                moved,
            );
        }
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "UI slot counts fit within f32 precision"
)]
fn child_slot(rect: Rect, index: usize, count: usize) -> Rect {
    let width = rect.width() / count as f32;
    let left = (index as f32).mul_add(width, rect.left());
    Rect::from_min_max(
        egui::pos2(left, rect.center().y),
        egui::pos2(left + width, rect.bottom()),
    )
}

fn drop_target(
    tree: &CreatureTree,
    rects: &[Rect],
    ids: &[Option<NodeId>],
    pointer: Pos2,
    single_node: bool,
) -> Option<Placement> {
    for (index, rect) in rects.iter().enumerate() {
        if !rect.contains(pointer) {
            continue;
        }
        let parent = ids[index]?;
        if pointer.y < rect.center().y {
            return single_node.then_some(Placement::Above(parent));
        }
        let children: Vec<_> = tree.nodes[index]
            .children
            .iter()
            .filter_map(|child| ids[child.0])
            .collect();
        let slot = (0..=children.len())
            .find(|slot| child_slot(*rect, *slot, children.len() + 1).contains(pointer))?;
        return Some(Placement::Child {
            parent,
            before: children.get(slot).copied(),
        });
    }
    None
}

fn paint_drop_zone(
    ui: &egui::Ui,
    tree: &CreatureTree,
    rects: &[Rect],
    destination: Placement,
    moved: NodeId,
) {
    let zone = match destination {
        Placement::Above(target) => {
            let rect = rects[target.0];
            Rect::from_min_max(rect.min, egui::pos2(rect.right(), rect.center().y))
        }
        Placement::Child { parent, before } => {
            let rect = rects[parent.0];
            let children: Vec<_> = tree.nodes[parent.0]
                .children
                .iter()
                .copied()
                .filter(|child| *child != moved)
                .collect();
            let selected = before
                .and_then(|before| children.iter().position(|child| *child == before))
                .unwrap_or(children.len());
            for slot in 0..=children.len() {
                let bounds = child_slot(rect, slot, children.len() + 1);
                ui.painter().rect_stroke(
                    bounds,
                    0.0,
                    Stroke::new(1.0, Color32::from_rgba_unmultiplied(80, 200, 230, 100)),
                    StrokeKind::Inside,
                );
            }
            child_slot(rect, selected, children.len() + 1)
        }
    };
    ui.painter()
        .rect_filled(zone, 0.0, Color32::from_rgba_unmultiplied(80, 200, 230, 40));
    ui.painter().rect_stroke(
        zone,
        0.0,
        Stroke::new(2.0, Color32::from_rgb(80, 200, 230)),
        StrokeKind::Inside,
    );
}

fn paint_node(
    painter: &egui::Painter,
    node: &Node,
    rect: Rect,
    reachable: bool,
    zoom: f32,
    editable: bool,
) -> Color32 {
    let fill = match node.action {
        Action::IsHeart { hp: 0, .. } => Color32::from_rgb(83, 43, 48),
        Action::IsHeart { .. } => Color32::from_rgb(44, 83, 64),
        Action::Damage { .. } => Color32::from_rgb(102, 62, 38),
        Action::HealSelf { .. } => Color32::from_rgb(42, 67, 100),
        Action::None => Color32::from_rgb(68, 57, 86),
    };
    let (fill, text_color) = if reachable {
        (fill, Color32::from_rgb(236, 238, 241))
    } else {
        (fill.gamma_multiply(0.30), Color32::from_gray(145))
    };
    painter.rect_filled(rect, 8.0 * zoom, fill);
    if editable {
        return text_color;
    }

    let action = match node.action {
        Action::IsHeart { hp, max_hp } => format!(
            "HP: {hp} / {}",
            max_hp.map_or_else(|| "∞".into(), |max_hp| max_hp.to_string())
        ),
        Action::Damage { amount } => format!("Attack: {amount}"),
        Action::HealSelf { amount } => format!("Heal: {amount}"),
        Action::None => "".into(),
    };
    let continuation = match node.continuation {
        Continuation::Always => "".into(),
        Continuation::Never => "Leaf".into(),
        Continuation::After { remaining } => format!("Wait: {remaining}"),
        Continuation::First { remaining } => format!("Passes: {remaining}"),
        Continuation::Period { period, remaining } => {
            format!("Wait: {remaining} / Period: {period}")
        }
        Continuation::Shuffle => "shuffle".into(),
    };

    for (text, position, font_size) in [
        (action, rect.center(), 17.0),
        (
            continuation,
            rect.center_bottom() - egui::vec2(0.0, 20.0 * zoom),
            13.0,
        ),
    ] {
        if text.is_empty() {
            continue;
        }

        painter.text(
            position,
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(font_size * zoom),
            text_color,
        );
    }
    text_color
}

fn layout(tree: &CreatureTree) -> Layout {
    let mut widths = vec![0.0; tree.nodes.len()];
    measure(tree, tree.root, &mut widths);

    let mut result = Layout {
        rects: vec![Rect::NOTHING; tree.nodes.len()],
        reachable: vec![false; tree.nodes.len()],
        size: Vec2::ZERO,
    };
    place(
        tree,
        tree.root,
        &widths,
        Pos2::new(PADDING, PADDING),
        true,
        &mut result,
    );
    result.size.x = PADDING.mul_add(2.0, widths[tree.root.0]);
    result.size.y += PADDING;
    result
}

fn measure(tree: &CreatureTree, id: NodeId, widths: &mut [f32]) -> f32 {
    let mut children_width = 0.0;
    for (index, child) in tree.nodes[id.0].children.iter().enumerate() {
        if index > 0 {
            children_width += GAP.x;
        }
        children_width += measure(tree, *child, widths);
    }
    widths[id.0] = CARD_SIZE.x.max(children_width);
    widths[id.0]
}

fn place(
    tree: &CreatureTree,
    id: NodeId,
    widths: &[f32],
    origin: Pos2,
    reachable: bool,
    result: &mut Layout,
) {
    let node = &tree.nodes[id.0];
    let rect = Rect::from_min_size(
        origin + egui::vec2((widths[id.0] - CARD_SIZE.x) / 2.0, 0.0),
        CARD_SIZE,
    );
    result.rects[id.0] = rect;
    result.reachable[id.0] = reachable;
    result.size.y = result.size.y.max(rect.bottom());

    let mut x = origin.x;
    for child in &node.children {
        place(
            tree,
            *child,
            widths,
            Pos2::new(x, origin.y + CARD_SIZE.y + GAP.y),
            reachable && node.will_visit_children(),
            result,
        );
        x += widths[child.0] + GAP.x;
    }
}

#[cfg(test)]
#[path = "tree_view_tests.rs"]
mod tests;
