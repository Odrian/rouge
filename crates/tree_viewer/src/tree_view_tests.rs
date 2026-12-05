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
fn moving_hit_tests_use_visible_positions_but_original_node_ids() {
    let world = demo::world();
    let left = Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 650.0));
    let right = left.translate(egui::vec2(420.0, 0.0));
    let movement = BranchMove {
        from_player: true,
        node: NodeId(2),
        to_player: false,
        destination: Placement::Child {
            parent: world.enemy.root,
            before: None,
        },
    };
    let (preview, _) = move_preview(&world.player, &world.enemy, Some(movement));
    let (layout, _) = fitted_layout(&preview[0], left);
    // Original node 4 becomes node 2 after previewing removal of nodes 2 and 3.
    let pointer = layout.rects[2].right_bottom() - egui::vec2(2.0, 2.0);
    let mut moving = Moving {
        from_player: true,
        node: NodeId(2),
        target: Some(movement),
        pointer: None,
    };
    let ctx = egui::Context::default();
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(840.0, 650.0))),
            events: vec![egui::Event::PointerMoved(pointer)],
            ..Default::default()
        },
        |ui| {
            let mut columns = [
                ui.new_child(egui::UiBuilder::new().max_rect(left)),
                ui.new_child(egui::UiBuilder::new().max_rect(right)),
            ];
            show_moving(&mut columns, &world.player, &world.enemy, &mut moving);
        },
    );
    output.textures_delta.clear();
    let target = moving.target.expect("valid new parent");
    assert!(target.to_player);
    assert_eq!(
        target.destination,
        Placement::Child {
            parent: NodeId(4),
            before: None
        }
    );
    let (preview, moved) = move_preview(&world.player, &world.enemy, Some(target));
    assert_eq!(moved, Some(NodeId(2)));
    assert_eq!(preview[0].nodes[4].children, vec![NodeId(5), NodeId(2)]);
    assert_eq!(
        world.player.nodes[4].children,
        vec![NodeId(5)],
        "preview must not edit the real tree"
    );
}

#[test]
fn card_halves_select_child_slots_or_insert_above() {
    let tree = demo::world().player;
    let (layout, _) = fitted_layout(
        &tree,
        Rect::from_min_size(Pos2::ZERO, egui::vec2(700.0, 800.0)),
    );
    let mut ids: Vec<_> = (0..tree.nodes.len())
        .map(|index| Some(NodeId(index)))
        .collect();
    let root = layout.rects[tree.root.0];
    for (x, before) in [
        (0.1, Some(NodeId(1))),
        (0.35, Some(NodeId(2))),
        (0.65, Some(NodeId(4))),
        (0.9, None),
    ] {
        let pointer = egui::pos2(egui::lerp(root.x_range(), x), root.bottom() - 2.0);
        assert_eq!(
            drop_target(&tree, &layout.rects, &ids, pointer, false),
            Some(Placement::Child {
                parent: tree.root,
                before
            })
        );
    }
    let upper = root.center_top() + egui::vec2(0.0, 2.0);
    assert_eq!(
        drop_target(&tree, &layout.rects, &ids, upper, true),
        Some(Placement::Above(tree.root))
    );
    assert_eq!(drop_target(&tree, &layout.rects, &ids, upper, false), None);
    let gap = egui::pos2(
        layout.rects[1].right().midpoint(layout.rects[2].left()),
        layout.rects[1].center().y,
    );
    assert_eq!(drop_target(&tree, &layout.rects, &ids, gap, true), None);
    // The branch being carried does not occupy an insertion slot.
    ids[2] = None;
    ids[3] = None;
    assert_eq!(
        drop_target(
            &tree,
            &layout.rects,
            &ids,
            root.center_bottom() - egui::vec2(0.0, 2.0),
            false
        ),
        Some(Placement::Child {
            parent: tree.root,
            before: Some(NodeId(4))
        })
    );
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
                assert!(
                    show(&mut canvas, "test", tree, &[tree.root], true, None)
                        .edits
                        .is_empty()
                );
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
