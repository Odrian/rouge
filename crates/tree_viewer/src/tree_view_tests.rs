use super::*;
use crate::demo;

#[test]
fn asymmetric_trees_fit_without_overlapping_cards() {
    let world = demo::world();
    for tree in [&world.player, &world.enemy] {
        let layout = layout(tree);
        let bounds = Rect::from_min_size(Pos2::ZERO, layout.size);

        for (index, rect) in layout.rects.iter().enumerate() {
            assert!(rect.is_finite());
            assert!(bounds.contains_rect(*rect));
            for other in &layout.rects[index + 1..] {
                assert!(!rect.intersects(*other));
            }
        }
    }
}

#[test]
fn reordering_moves_whole_subtrees_without_changing_node_identity() {
    let mut tree = demo::world().enemy;
    let before = layout(&tree);
    assert!(before.rects[1].center().x < before.rects[3].center().x);

    tree.nodes[tree.root.0].children.reverse();
    let after = layout(&tree);
    assert!(after.rects[3].center().x < after.rects[1].center().x);
    assert!(after.rects[4].center().x < after.rects[2].center().x);
    assert!(after.rects[6].center().x < after.rects[2].center().x);
}

#[test]
fn rendering_fits_resized_viewports_and_growing_trees_without_scroll() {
    let mut wide = demo::world().player;
    let mut deep = wide.clone();
    let mut parent = deep.root;
    for _ in 0..30 {
        let id = NodeId(wide.nodes.len());
        wide.nodes.push(Node {
            action: Action::None,
            continuation: Continuation::Always,
            children: vec![],
        });
        wide.nodes[wide.root.0].children.push(id);

        let id = NodeId(deep.nodes.len());
        deep.nodes.push(Node {
            action: Action::None,
            continuation: Continuation::Always,
            children: vec![],
        });
        deep.nodes[parent.0].children.push(id);
        parent = id;
    }
    let ctx = egui::Context::default();
    for tree in [&demo::world().player, &wide, &deep] {
        let tree_size = layout(tree).size;
        for size in [
            egui::vec2(380.0, 400.0),
            egui::vec2(700.0, 800.0),
            tree_size * 2.0,
        ] {
            let bounds = Rect::from_min_size(egui::pos2(10.0, 10.0), size);
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let mut canvas = ui.new_child(egui::UiBuilder::new().max_rect(bounds));
                assert!(show(&mut canvas, "test", tree, &[tree.root], true).is_empty());
                assert!(
                    bounds.expand(0.1).contains_rect(canvas.min_rect()),
                    "tree of size {tree_size:?} overflows {bounds:?}: {:?}",
                    canvas.min_rect()
                );
            });
            output.textures_delta.clear();
            let cards: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|shape| {
                    if let egui::epaint::Shape::Rect(card) = &shape.shape
                        && card.fill != Color32::TRANSPARENT
                    {
                        Some(card.rect)
                    } else {
                        None
                    }
                })
                .collect();
            assert_eq!(cards.len(), tree.nodes.len());
            for card in &cards {
                assert!(bounds.contains_rect(*card));
            }
            let expected_zoom = (size.x / tree_size.x).min(size.y / tree_size.y).min(1.0);
            assert!((cards[0].width() / CARD_SIZE.x - expected_zoom).abs() < 0.001);
        }
    }
}
