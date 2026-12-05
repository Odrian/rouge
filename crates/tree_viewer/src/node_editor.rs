use eframe::egui::{self, Color32, FontId, Rect, Sense, Ui};
use tree_logic::{Action, Continuation, CreatureTree, Node, NodeId};

#[derive(Clone, Copy)]
pub enum Number {
    Hp,
    MaxHp,
    Amount,
    Remaining,
    Period,
}

pub enum Edit {
    Action(NodeId, Action),
    Continuation(NodeId, Continuation),
    Number(NodeId, Number, u32),
    AddChild(NodeId),
    Delete(NodeId),
    RemoveHpLimit(NodeId),
}

pub fn apply(tree: &mut CreatureTree, edits: &[Edit]) {
    let mut deleted = Vec::new();
    for edit in edits {
        match *edit {
            Edit::Delete(id) => deleted.push(id),
            Edit::RemoveHpLimit(id) => {
                if let Action::IsHeart { max_hp, .. } = &mut tree.nodes[id.0].action {
                    *max_hp = None;
                }
            }
            Edit::Action(id, action) => tree.nodes[id.0].action = action,
            Edit::Continuation(id, continuation) => tree.nodes[id.0].continuation = continuation,
            Edit::Number(id, field, value) => {
                let node = &mut tree.nodes[id.0];
                match field {
                    Number::Hp => {
                        if let Action::IsHeart { hp, .. } = &mut node.action {
                            *hp = value;
                        }
                    }
                    Number::MaxHp => {
                        if let Action::IsHeart { max_hp, .. } = &mut node.action {
                            *max_hp = Some(value);
                        }
                    }
                    Number::Amount => {
                        if let Action::Damage { amount } | Action::HealSelf { amount } =
                            &mut node.action
                        {
                            *amount = value;
                        }
                    }
                    Number::Period => {
                        if let Continuation::Period { remaining, .. } = node.continuation {
                            node.continuation = Continuation::new_period(remaining, value);
                        }
                    }
                    Number::Remaining => match node.continuation {
                        Continuation::After { .. } => {
                            node.continuation = Continuation::new_after(value);
                        }
                        Continuation::First { .. } => {
                            node.continuation = Continuation::new_first(value);
                        }
                        Continuation::Period { period, .. } => {
                            node.continuation = Continuation::new_period(value, period.get());
                        }
                        _ => {}
                    },
                }
            }
            Edit::AddChild(parent) => {
                let id = NodeId(tree.nodes.len());
                tree.nodes.push(Node {
                    action: Action::None,
                    continuation: Continuation::Always,
                    children: Vec::new(),
                });
                tree.nodes[parent.0].children.push(id);
            }
        }
    }
    // Finish all edits using the old IDs before compacting the node array.
    if !deleted.is_empty() {
        tree.delete_branches(&deleted);
    }
}

pub fn show(
    ui: &mut Ui,
    node: &Node,
    id: NodeId,
    rect: Rect,
    zoom: f32,
    color: Color32,
    removable: bool,
) -> Vec<Edit> {
    ui.spacing_mut().item_spacing *= zoom;
    ui.spacing_mut().button_padding *= zoom;
    ui.spacing_mut().interact_size *= zoom;

    let mut edits = Vec::new();
    let plus = Rect::from_min_size(
        rect.right_top() + egui::vec2(-28.0, 4.0) * zoom,
        egui::vec2(24.0, 22.0) * zoom,
    );
    if ui
        .put(
            plus,
            egui::Button::new(egui::RichText::new("+").size(13.0 * zoom)).frame(false),
        )
        .clicked()
    {
        edits.push(Edit::AddChild(id));
    }

    if removable {
        let delete = plus.translate(egui::vec2(-20.0 * zoom, 0.0));
        if ui
            .put(
                delete,
                egui::Button::new(egui::RichText::new("×").size(13.0 * zoom)).frame(false),
            )
            .on_hover_text("Delete branch")
            .clicked()
        {
            edits.push(Edit::Delete(id));
        }
    }

    let action_parts = match node.action {
        Action::None => vec![Part::Text("")],
        Action::IsHeart { hp, max_hp } => vec![
            Part::Text("HP: "),
            Part::Number(Number::Hp, Some(hp)),
            Part::Text(" / "),
            Part::Number(Number::MaxHp, max_hp),
        ],
        Action::Damage { amount } => vec![
            Part::Text("Attack: "),
            Part::Number(Number::Amount, Some(amount)),
        ],
        Action::HealSelf { amount } => vec![
            Part::Text("Heal: "),
            Part::Number(Number::Amount, Some(amount)),
        ],
    };
    ui.push_id("action", |ui| {
        let (response, changes) = row(
            ui,
            id,
            &action_parts,
            Rect::from_center_size(rect.center(), egui::vec2(rect.width(), 26.0 * zoom)),
            &FontId::proportional(17.0 * zoom),
            color,
        );
        edits.extend(changes);
        let response = response.on_hover_text("Change action");
        egui::Popup::menu(&response).show(|ui| {
            for (name, action) in [
                ("None", Action::None),
                ("HP", Action::new_full_heart(10)),
                ("Attack", Action::new_damage(1)),
                ("Heal", Action::new_heal(1)),
            ] {
                let selected =
                    core::mem::discriminant(&node.action) == core::mem::discriminant(&action);
                if ui.selectable_label(selected, name).clicked() {
                    if !selected {
                        edits.push(Edit::Action(id, action));
                    }
                    ui.close();
                }
            }
        });
    });

    let gate_parts = match node.continuation {
        Continuation::Always => vec![Part::Text("")],
        Continuation::Never => vec![Part::Text("Leaf")],
        Continuation::After { remaining } => vec![
            Part::Text("Wait: "),
            Part::Number(Number::Remaining, Some(remaining.get())),
        ],
        Continuation::First { remaining } => vec![
            Part::Text("Passes: "),
            Part::Number(Number::Remaining, Some(remaining.get())),
        ],
        Continuation::Period { remaining, period } => vec![
            Part::Text("Wait: "),
            Part::Number(Number::Remaining, Some(remaining)),
            Part::Text(" / Period: "),
            Part::Number(Number::Period, Some(period.get())),
        ],
        Continuation::Shuffle => vec![Part::Text("shuffle")],
    };
    ui.push_id("continuation", |ui| {
        let (response, changes) = row(
            ui,
            id,
            &gate_parts,
            Rect::from_center_size(
                rect.center_bottom() - egui::vec2(0.0, 20.0 * zoom),
                egui::vec2(rect.width(), 24.0 * zoom),
            ),
            &FontId::proportional(13.0 * zoom),
            color,
        );
        edits.extend(changes);
        let response = response.on_hover_text("Change continuation");
        egui::Popup::menu(&response).show(|ui| {
            for (name, continuation) in [
                ("Always", Continuation::Always),
                ("Never", Continuation::Never),
                ("Wait", Continuation::new_after(1)),
                ("Passes", Continuation::new_first(1)),
                ("Period", Continuation::new_period(0, 2)),
                ("Shuffle", Continuation::Shuffle),
            ] {
                let selected = core::mem::discriminant(&node.continuation)
                    == core::mem::discriminant(&continuation);
                if ui.selectable_label(selected, name).clicked() {
                    edits.push(Edit::Continuation(
                        id,
                        if selected {
                            node.continuation
                        } else {
                            continuation
                        },
                    ));
                    ui.close();
                }
            }
        });
    });
    edits
}

enum Part {
    Text(&'static str),
    Number(Number, Option<u32>),
}

fn row(
    ui: &mut Ui,
    node: NodeId,
    parts: &[Part],
    rect: Rect,
    font: &FontId,
    color: Color32,
) -> (egui::Response, Vec<Edit>) {
    let buffers: Vec<_> = parts
        .iter()
        .enumerate()
        .map(|(index, part)| {
            if matches!(part, Part::Number(..)) {
                let id = ui.scope_id().with(("number", index));
                ui.ctx().data_mut(|data| data.get_temp::<String>(id))
            } else {
                None
            }
        })
        .collect();
    let galleys: Vec<_> = parts
        .iter()
        .zip(&buffers)
        .map(|(part, buffer)| {
            let text = match part {
                Part::Text(text) => (*text).into(),
                Part::Number(_, value) => buffer
                    .clone()
                    .unwrap_or_else(|| value.map_or_else(|| "∞".into(), |value| value.to_string())),
            };
            ui.painter().layout_no_wrap(text, font.clone(), color)
        })
        .collect();
    let widths: Vec<_> = galleys
        .iter()
        .zip(&buffers)
        .map(|(galley, buffer)| {
            if buffer.is_some() {
                galley.size().x.max(font.size) + 4.0
            } else {
                galley.size().x
            }
        })
        .collect();
    let width: f32 = widths.iter().sum();
    let mut x = rect.center().x - width / 2.0;
    let label_rect = if width == 0.0 {
        rect
    } else {
        Rect::from_center_size(
            egui::pos2(x + galleys[0].size().x / 2.0, rect.center().y),
            egui::vec2(galleys[0].size().x, rect.height()),
        )
    };
    let label = ui
        .interact(label_rect, ui.scope_id().with("label"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let mut edits = Vec::new();

    for (index, ((part, galley), buffer)) in parts.iter().zip(galleys).zip(buffers).enumerate() {
        let size = egui::vec2(widths[index], galley.size().y.max(font.size));
        let position = egui::pos2(x, rect.center().y - size.y / 2.0);
        let text_rect = Rect::from_min_size(position, size);
        x += size.x;

        if let Part::Number(field, value) = *part {
            let id = ui.scope_id().with(("number", index));
            if let Some(mut buffer) = buffer {
                let mut input_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(text_rect)
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                let response = input_ui.add(
                    egui::TextEdit::singleline(&mut buffer)
                        .id(id)
                        .font(font.clone())
                        .hint_text(if matches!(field, Number::MaxHp) {
                            "∞" // show infinity with empty input MaxHp
                        } else {
                            ""
                        })
                        .text_color(color)
                        .frame(egui::Frame::NONE)
                        .margin(0)
                        .desired_width(text_rect.width())
                        .clip_text(false),
                );
                if response.changed() {
                    ui.ctx().request_repaint();
                }
                let cancel = ui.input(|input| input.key_pressed(egui::Key::Escape));
                let commit =
                    response.lost_focus() || ui.input(|input| input.key_pressed(egui::Key::Enter));
                if cancel || commit {
                    if !cancel {
                        if matches!(field, Number::MaxHp) && buffer.trim().is_empty() {
                            edits.push(Edit::RemoveHpLimit(node));
                        } else if let Ok(value) = buffer.parse::<u32>() {
                            edits.push(Edit::Number(node, field, value));
                        }
                    }
                    ui.ctx().data_mut(|data| data.remove::<String>(id));
                    response.surrender_focus();
                    ui.ctx().request_repaint();
                } else {
                    ui.ctx().data_mut(|data| data.insert_temp(id, buffer));
                }
            } else {
                ui.painter().galley(position, galley, color);
                if ui
                    .interact(text_rect, id, Sense::click())
                    .on_hover_cursor(egui::CursorIcon::Text)
                    .clicked()
                {
                    ui.ctx().data_mut(|data| {
                        data.insert_temp(
                            id,
                            value.map_or_else(String::new, |value| value.to_string()),
                        )
                    });
                    ui.ctx().memory_mut(|memory| memory.request_focus(id));
                    ui.ctx().request_repaint();
                }
            }
        } else {
            ui.painter().galley(position, galley, color);
        }
    }
    (label, edits)
}

#[cfg(test)]
#[path = "node_editor_tests.rs"]
mod tests;
