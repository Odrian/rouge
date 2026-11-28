use crate::node_editor::{self, Edit};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use tree_logic::{Action, Continuation, CreatureTree, Node, NodeId};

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
    zoom: f32,
    next_path: &[NodeId],
    editable: bool,
) -> Vec<Edit> {
    let mut edits = Vec::new();
    let mut layout = layout(tree);
    for node in next_path {
        layout.reachable[node.0] = true;
    }
    egui::ScrollArea::both()
        .id_salt(id)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let scaled_size = layout.size * zoom;
            let size = scaled_size.max(ui.available_size());
            let (canvas, _) = ui.allocate_exact_size(size, Sense::hover());
            let origin = canvas.min + egui::vec2((size.x - scaled_size.x) / 2.0, 0.0);
            let screen_rect = |rect: Rect| {
                Rect::from_min_max(
                    origin + rect.min.to_vec2() * zoom,
                    origin + rect.max.to_vec2() * zoom,
                )
            };
            let painter = ui.painter().clone();

            for (index, node) in tree.nodes.iter().enumerate() {
                let parent = screen_rect(layout.rects[index]);
                for child in &node.children {
                    let child_rect = screen_rect(layout.rects[child.0]);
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
                    screen_rect(layout.rects[index]),
                    layout.reachable[index],
                    zoom,
                    editable,
                );
                if editable {
                    ui.push_id((id, index), |ui| {
                        edits.extend(node_editor::show(
                            ui,
                            node,
                            NodeId(index),
                            screen_rect(layout.rects[index]),
                            zoom,
                            text_color,
                        ));
                    });
                }
                if next_path.last() == Some(&NodeId(index)) {
                    painter.rect_stroke(
                        screen_rect(layout.rects[index]).expand(3.0 * zoom),
                        10.0 * zoom,
                        Stroke::new(2.5 * zoom, Color32::from_rgb(255, 220, 120)),
                        StrokeKind::Outside,
                    );
                }
            }
        });
    edits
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
        Action::IsHeart { hp, max_hp } => format!("HP: {hp} / {max_hp}"),
        Action::Damage { amount } => format!("Attack: {amount}"),
        Action::HealSelf { amount } => format!("Heal: {amount}"),
        Action::None => "".into(),
    };
    let continuation = match node.continuation {
        Continuation::Always => "".into(),
        Continuation::Never => "Лист".into(),
        Continuation::After { remaining } => format!("Wait: {remaining}"),
        Continuation::First { remaining } => format!("Passes: {remaining}"),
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
