use super::*;

fn frame(
    ctx: &egui::Context,
    events: Vec<egui::Event>,
) -> (Rect, Vec<Edit>, Vec<egui::epaint::ClippedShape>) {
    let mut result = None;
    let mut output = ctx.run_ui(
        egui::RawInput {
            events,
            ..Default::default()
        },
        |ui| {
            let (response, edits) = row(
                ui,
                NodeId(3),
                &[
                    Part::Text("Attack: "),
                    Part::Number(Number::Amount, 4, u32::MAX),
                ],
                Rect::from_min_size(egui::pos2(20.0, 20.0), egui::vec2(156.0, 30.0)),
                &FontId::proportional(17.0),
                Color32::WHITE,
            );
            result = Some((response.rect, edits));
        },
    );
    output.textures_delta.clear();
    let (label, edits) = result.expect("UI was rendered");
    (label, edits, output.shapes)
}

fn key(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

#[test]
fn plain_number_click_supports_text_input_and_commit() {
    let ctx = egui::Context::default();
    let (label, _, _) = frame(&ctx, vec![]);
    let pos = egui::pos2(label.right() + 3.0, label.center().y);
    for pressed in [true, false] {
        let (_, edits, _) = frame(
            &ctx,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        assert!(edits.is_empty());
    }
    // Give TextEdit a frame to acquire the focus requested by clicking the text.
    let _ = frame(&ctx, vec![]);
    let (_, edits, mut shapes) = frame(
        &ctx,
        vec![
            key(egui::Key::A, egui::Modifiers::COMMAND),
            egui::Event::Text("4294967295".into()),
        ],
    );
    assert!(edits.is_empty());

    // Check the actual text clipping on the input frame and after layout catches up.
    for _ in 0..2 {
        let (clip, text) = shapes
            .iter()
            .find_map(|shape| {
                if let egui::epaint::Shape::Text(text) = &shape.shape
                    && text.galley.job.text == "4294967295"
                {
                    Some((shape.clip_rect, text))
                } else {
                    None
                }
            })
            .expect("typed number is painted");
        assert!(
            clip.contains_rect(text.galley.rect.translate(text.pos.to_vec2())),
            "number input clips the typed digits"
        );
        let (_, edits, next_shapes) = frame(&ctx, vec![]);
        assert!(edits.is_empty());
        shapes = next_shapes;
    }

    let (_, edits, _) = frame(&ctx, vec![key(egui::Key::Enter, egui::Modifiers::NONE)]);
    assert!(matches!(
        edits.as_slice(),
        [Edit::Number(NodeId(3), Number::Amount, u32::MAX)]
    ));
}
