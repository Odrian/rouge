use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use tree_logic::{Action, Continuation, CreatureTree, Node, NodeId};

const CARD_SIZE: Vec2 = Vec2::new(190.0, 96.0);
const GAP: Vec2 = Vec2::new(20.0, 60.0);
const PADDING: f32 = 16.0;

struct Layout {
    rects: Vec<Rect>,
    reachable: Vec<bool>,
    size: Vec2,
}

pub fn show(ui: &mut egui::Ui, id: &str, tree: &CreatureTree, zoom: f32) {
    let layout = layout(tree);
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
            let painter = ui.painter();

            for (index, node) in tree.nodes.iter().enumerate() {
                let parent = screen_rect(layout.rects[index]);
                for child in &node.children {
                    let child_rect = screen_rect(layout.rects[child.0]);
                    let color = if layout.reachable[child.0] {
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
                paint_node(
                    painter,
                    node,
                    NodeId(index),
                    screen_rect(layout.rects[index]),
                    layout.reachable[index],
                    zoom,
                );
            }
        });
}

fn paint_node(
    painter: &egui::Painter,
    node: &Node,
    id: NodeId,
    rect: Rect,
    reachable: bool,
    zoom: f32,
) {
    let color = match node.action {
        Action::IsHeart { hp: 0, .. } => Color32::from_rgb(160, 75, 75),
        Action::IsHeart { .. } => Color32::from_rgb(110, 200, 145),
        Action::Damage { .. } => Color32::from_rgb(240, 155, 100),
        Action::HealSelf { .. } => Color32::from_rgb(110, 180, 235),
        Action::None => Color32::from_rgb(190, 160, 220),
    };
    let color = if reachable {
        color
    } else {
        color.gamma_multiply(0.45)
    };
    painter.rect_filled(rect, 6.0, Color32::from_rgb(28, 32, 40));
    painter.rect_stroke(
        rect,
        6.0,
        Stroke::new(1.5 * zoom, color),
        StrokeKind::Inside,
    );

    let action = match node.action {
        Action::IsHeart { hp, max_hp } => format!("Сердце: {hp} / {max_hp}"),
        Action::Damage { amount } => format!("Урон: {amount}"),
        Action::HealSelf { amount } => format!("Лечение: {amount}"),
        Action::None => "".into(),
    };
    let continuation = match node.continuation {
        Continuation::Always => "".into(),
        Continuation::Never => "Лист".into(),
        Continuation::After { remaining } => format!("Ждёт: {remaining}"),
        Continuation::First { remaining } => format!("Осталось: {remaining}"),
        Continuation::Shuffle => "shuffle".into(),
    };

    let center = rect.center().x;
    for (text, offset, font_size) in [
        (action, 44.0_f32, 17.0),
        (continuation, 74.0, 13.0),
    ] {
        painter.text(
            Pos2::new(center, offset.mul_add(zoom, rect.top())),
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(font_size * zoom),
            color,
        );
    }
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
