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
