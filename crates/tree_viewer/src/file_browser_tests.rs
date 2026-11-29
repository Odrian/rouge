use super::*;
use tree_logic::{Action, Continuation, Node, NodeId};

fn tree(name: &str) -> CreatureTree {
    CreatureTree {
        name: name.into(),
        root: NodeId(0),
        nodes: vec![Node {
            action: Action::new_full_heart(10),
            continuation: Continuation::Always,
            children: vec![],
        }],
    }
}

fn frame(
    ctx: &egui::Context,
    browser: &mut FileBrowser,
    events: Vec<egui::Event>,
) -> (Option<FileAction>, Vec<egui::epaint::ClippedShape>) {
    let mut action = None;
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1000.0, 700.0),
            )),
            events,
            ..Default::default()
        },
        |ui| {
            action = show(ui.ctx(), browser, &tree("current"));
        },
    );
    output.textures_delta.clear();
    (action, output.shapes)
}

fn click(ctx: &egui::Context, browser: &mut FileBrowser, pos: egui::Pos2) -> Option<FileAction> {
    let mut action = None;
    for pressed in [true, false] {
        (action, _) = frame(
            ctx,
            browser,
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
    }
    action
}

fn text_position(shapes: &[egui::epaint::ClippedShape], name: &str) -> egui::Pos2 {
    shapes
        .iter()
        .find_map(|shape| {
            if let egui::epaint::Shape::Text(text) = &shape.shape
                && text.galley.job.text == name
            {
                Some(text.pos + text.galley.rect.center().to_vec2())
            } else {
                None
            }
        })
        .expect("visible text")
}

#[test]
fn opening_lists_files_selects_by_name_and_keeps_load_errors_visible() {
    let name = format!(
        "test-browser-{}-{}",
        std::process::id(),
        rand::random::<u64>()
    );
    let bad = format!("{name}-bad");
    storage::save_tree(&name, &tree(&name)).expect("save fixture");
    let directory = storage::saved_trees_dir().expect("directory");
    std::fs::write(directory.join(format!("{bad}.json")), "{").expect("invalid fixture");
    for mode in [FileMode::Save, FileMode::Load] {
        let browser = open(true, mode, &name);
        assert!(browser.new_name.is_empty());
        let index = browser
            .entries
            .iter()
            .position(|entry| entry.name == name)
            .expect("saved entry");
        assert_eq!(browser.selected, Some(Selection::Tree(index)));
        assert!(browser.entries[index].tree.is_ok());
        assert!(
            browser
                .entries
                .iter()
                .find(|entry| entry.name == bad)
                .expect("invalid entry")
                .tree
                .is_err()
        );
    }
    assert_eq!(
        open(false, FileMode::Save, &format!("{name}-missing")).selected,
        Some(Selection::New)
    );
    assert_eq!(
        open(false, FileMode::Load, &format!("{name}-missing")).selected,
        None
    );
    for name in [name, bad] {
        std::fs::remove_file(directory.join(format!("{name}.json"))).expect("remove fixture");
    }
}

#[test]
fn grid_selects_previews_resolves_new_name_conflicts_and_closes_outside() {
    let ctx = egui::Context::default();
    let mut browser = FileBrowser {
        player: true,
        mode: FileMode::Save,
        entries: vec![
            Entry {
                name: "alpha".into(),
                tree: Ok(tree("alpha")),
            },
            Entry {
                name: "broken".into(),
                tree: Err("invalid JSON".into()),
            },
        ],
        selected: Some(Selection::New),
        scroll_to_selected: true,
        new_name: "fresh".into(),
        error: None,
    };
    let _ = frame(&ctx, &mut browser, vec![]);
    let (_, shapes) = frame(&ctx, &mut browser, vec![]);
    let alpha = text_position(&shapes, "alpha");
    let broken = text_position(&shapes, "broken");
    assert_eq!(
        click(&ctx, &mut browser, text_position(&shapes, "Сохранить")),
        Some(FileAction::Save("fresh".into()))
    );
    assert!(click(&ctx, &mut browser, alpha + egui::vec2(0.0, 70.0)).is_none());
    assert_eq!(browser.selected, Some(Selection::Tree(0)));
    assert!(click(&ctx, &mut browser, broken).is_none());
    assert_eq!(browser.selected, Some(Selection::Tree(0)));

    let (_, shapes) = frame(&ctx, &mut browser, vec![]);
    assert!(click(&ctx, &mut browser, text_position(&shapes, "fresh")).is_none());
    assert_eq!(browser.selected, Some(Selection::New));
    let _ = frame(
        &ctx,
        &mut browser,
        vec![
            egui::Event::Key {
                key: egui::Key::A,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            },
            egui::Event::Text("alpha".into()),
        ],
    );
    let _ = frame(
        &ctx,
        &mut browser,
        vec![egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert_eq!(browser.selected, Some(Selection::Tree(0)));
    let (_, shapes) = frame(&ctx, &mut browser, vec![]);
    assert_eq!(
        click(&ctx, &mut browser, text_position(&shapes, "Сохранить")),
        Some(FileAction::Save("alpha".into()))
    );
    assert_eq!(
        click(&ctx, &mut browser, egui::pos2(1.0, 1.0)),
        Some(FileAction::Close)
    );
    assert_eq!(
        browser.entries[0].tree.as_ref().expect("preview").name,
        "alpha"
    );
}

#[test]
fn initial_new_selection_is_scrolled_into_view_in_a_large_grid() {
    let ctx = egui::Context::default();
    let mut browser = FileBrowser {
        player: true,
        mode: FileMode::Save,
        entries: (0..20)
            .map(|index| {
                let name = format!("tree-{index}");
                Entry {
                    tree: Ok(tree(&name)),
                    name,
                }
            })
            .collect(),
        selected: Some(Selection::New),
        scroll_to_selected: true,
        new_name: String::new(),
        error: None,
    };
    // Scroll animations are disabled to inspect the final viewport deterministically.
    ctx.all_styles_mut(|style| style.scroll_animation = egui::style::ScrollAnimation::none());
    let mut shapes = Vec::new();
    for _ in 0..4 {
        (_, shapes) = frame(&ctx, &mut browser, vec![]);
    }
    let visible_new = shapes.iter().any(|shape| {
        if let egui::epaint::Shape::Text(text) = &shape.shape
            && text.galley.job.text == "Имя дерева"
        {
            shape
                .clip_rect
                .contains_rect(text.galley.rect.translate(text.pos.to_vec2()))
        } else {
            false
        }
    });
    assert!(
        visible_new,
        "the selected New cell must be visible without manual scrolling"
    );
    assert_eq!(browser.selected, Some(Selection::New));
    assert!(!shapes.iter().any(|shape| matches!(&shape.shape, egui::epaint::Shape::Text(text) if text.galley.job.text == "New")));
    assert!(click(&ctx, &mut browser, text_position(&shapes, "Сохранить")).is_none());
}

#[test]
fn load_has_no_new_cell_and_empty_lists_are_displayed() {
    let ctx = egui::Context::default();
    let mut browser = FileBrowser {
        player: false,
        mode: FileMode::Load,
        entries: vec![],
        selected: None,
        scroll_to_selected: true,
        new_name: "unused".into(),
        error: None,
    };
    let _ = frame(&ctx, &mut browser, vec![]);
    let (_, shapes) = frame(&ctx, &mut browser, vec![]);
    let _ = text_position(&shapes, "Нет сохранённых деревьев");
    assert!(click(&ctx, &mut browser, text_position(&shapes, "Загрузить")).is_none());
    assert!(!shapes.iter().any(|shape| matches!(&shape.shape, egui::epaint::Shape::Text(text) if text.galley.job.text == "unused")));
    assert_eq!(browser.selected, None);
}
