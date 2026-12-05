use crate::{FileMode, tree_view};
use eframe::egui::{self, Align2, Color32, Rect, Sense, Stroke, StrokeKind};
use tree_logic::{CreatureTree, storage};

struct Entry {
    name: String,
    tree: Result<CreatureTree, String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Selection {
    Tree(usize),
    New,
}

#[derive(Debug, PartialEq, Eq)]
pub enum FileAction {
    Close,
    Save(String),
    Load(String),
    Delete(String),
}

pub struct FileBrowser {
    pub player: bool,
    mode: FileMode,
    entries: Vec<Entry>,
    selected: Option<Selection>,
    scroll_to_selected: bool,
    new_name: String,
    confirm_delete: Option<usize>,
    pub error: Option<String>,
}

pub fn open(player: bool, mode: FileMode, name: &str) -> FileBrowser {
    let (entries, error) = match storage::list_trees() {
        Ok(names) => (
            names
                .into_iter()
                .map(|name| {
                    let tree = storage::load_tree(&name).map_err(|error| error.to_string());
                    Entry { name, tree }
                })
                .collect::<Vec<_>>(),
            None,
        ),
        Err(error) => (Vec::new(), Some(error.to_string())),
    };
    let selected = entries
        .iter()
        .position(|entry| entry.name == name)
        .map(Selection::Tree)
        .or_else(|| (mode == FileMode::Save).then_some(Selection::New));
    FileBrowser {
        player,
        mode,
        entries,
        selected,
        scroll_to_selected: true,
        new_name: String::new(),
        confirm_delete: None,
        error,
    }
}

pub fn delete(browser: &mut FileBrowser, name: &str) -> std::io::Result<()> {
    storage::delete_tree(name)?;
    if let Some(index) = browser.entries.iter().position(|entry| entry.name == name) {
        browser.entries.remove(index);
        if let Some(Selection::Tree(selected)) = browser.selected {
            if selected == index {
                browser.selected = (browser.mode == FileMode::Save).then_some(Selection::New);
                browser.scroll_to_selected = true;
            } else if selected > index {
                browser.selected = Some(Selection::Tree(selected - 1));
            }
        }
    }
    browser.confirm_delete = None;
    Ok(())
}

/// Selection alone does not modify trees or files; the viewer handles the returned action.
pub fn show(
    ctx: &egui::Context,
    browser: &mut FileBrowser,
    current: &CreatureTree,
) -> Option<FileAction> {
    let mut action = None;
    let size = (ctx.content_rect().size() - egui::vec2(128.0, 128.0)).max(egui::Vec2::ZERO);
    let id = egui::Id::unique("tree_files");
    let response = egui::Modal::new(id)
        .area(egui::Modal::default_area(id).fade_in(false))
        .show(ctx, |ui| {
            ui.set_min_size(size);
            ui.set_max_size(size);
            ui.heading(match browser.mode {
                FileMode::Save => "Save tree",
                FileMode::Load => "Load tree",
            });
            if let Some(error) = &browser.error {
                ui.colored_label(Color32::LIGHT_RED, error);
            }
            let height = (ui.available_height() - 36.0 - ui.spacing().item_spacing.y).max(0.0);
            egui::ScrollArea::vertical()
                .id_salt("tree_files_grid")
                .max_height(height)
                .min_scrolled_height(height)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let tile_width = ui.available_width().min(260.0);
                    ui.spacing_mut().item_spacing = egui::vec2(12.0, 12.0);
                    ui.horizontal_wrapped(|ui| {
                        let count =
                            browser.entries.len() + usize::from(browser.mode == FileMode::Save);
                        if count == 0 && browser.error.is_none() {
                            ui.label("empty");
                        }
                        for index in 0..count {
                            let is_new = index == browser.entries.len();
                            let selection = if is_new {
                                Selection::New
                            } else {
                                Selection::Tree(index)
                            };
                            let selectable = is_new || browser.entries[index].tree.is_ok();
                            let (rect, response) = ui
                                .allocate_exact_size(egui::vec2(tile_width, 240.0), Sense::click());
                            if selectable && response.clicked() {
                                browser.selected = Some(selection);
                            }
                            if browser.scroll_to_selected && browser.selected == Some(selection) {
                                ui.scroll_to_rect(rect, None);
                                browser.scroll_to_selected = false;
                            }
                            let mut tile_ui = ui.new_child(
                                egui::UiBuilder::new()
                                    .id_salt(("tile", index))
                                    .max_rect(rect),
                            );
                            let ui = &mut tile_ui;
                            ui.painter()
                                .rect_filled(rect, 6.0, ui.visuals().extreme_bg_color);
                            ui.painter().rect_stroke(
                                rect,
                                6.0,
                                Stroke::new(
                                    if browser.selected == Some(selection) {
                                        2.0
                                    } else {
                                        1.0
                                    },
                                    if browser.selected == Some(selection) {
                                        Color32::from_rgb(255, 220, 120)
                                    } else {
                                        ui.visuals().widgets.noninteractive.bg_stroke.color
                                    },
                                ),
                                StrokeKind::Inside,
                            );
                            let heading_rect = Rect::from_min_size(
                                rect.min + egui::vec2(8.0, 4.0),
                                egui::vec2(tile_width - 16.0, 26.0),
                            );
                            if is_new {
                                let response = ui.put(
                                    heading_rect,
                                    egui::TextEdit::singleline(&mut browser.new_name)
                                        .id(id.with("new_name"))
                                        .hint_text("Name of tree")
                                        .font(egui::FontId::proportional(16.0))
                                        .align(Align2::CENTER_CENTER),
                                );
                                if response.gained_focus() {
                                    browser.selected = Some(Selection::New);
                                }
                                if response.lost_focus()
                                    && browser.selected == Some(Selection::New)
                                    && let Some(existing) = browser
                                        .entries
                                        .iter()
                                        .position(|entry| entry.name == browser.new_name)
                                {
                                    browser.selected = Some(Selection::Tree(existing));
                                    browser.scroll_to_selected = true;
                                    ui.ctx().request_repaint();
                                }
                            } else {
                                let delete_rect = Rect::from_min_size(
                                    egui::pos2(heading_rect.right() - 26.0, heading_rect.top()),
                                    egui::vec2(26.0, 26.0),
                                );
                                if ui
                                    .put(delete_rect, egui::Button::new("×").frame(false))
                                    .on_hover_text("Delete tree")
                                    .clicked()
                                {
                                    browser.confirm_delete = Some(index);
                                }
                                ui.put(
                                    Rect::from_min_max(
                                        heading_rect.min,
                                        egui::pos2(delete_rect.left() - 4.0, heading_rect.bottom()),
                                    ),
                                    egui::Label::new(
                                        egui::RichText::new(&browser.entries[index].name)
                                            .size(16.0),
                                    )
                                    .truncate(),
                                );
                            }
                            let mut preview_rect = rect.shrink(8.0);
                            preview_rect.min.y += 28.0;
                            if browser.confirm_delete == Some(index) && !is_new {
                                let buttons = Rect::from_min_size(
                                    egui::pos2(
                                        rect.center().x - 86.0,
                                        preview_rect.bottom() - 28.0,
                                    ),
                                    egui::vec2(80.0, 28.0),
                                );
                                if ui.put(buttons, egui::Button::new("Delete")).clicked() {
                                    action = Some(FileAction::Delete(
                                        browser.entries[index].name.clone(),
                                    ));
                                }
                                if ui
                                    .put(
                                        buttons.translate(egui::vec2(92.0, 0.0)),
                                        egui::Button::new("Cancel"),
                                    )
                                    .clicked()
                                {
                                    browser.confirm_delete = None;
                                }
                                preview_rect.max.y -= 36.0;
                            }
                            let tree = if is_new {
                                Ok(current)
                            } else {
                                browser.entries[index].tree.as_ref()
                            };
                            match tree {
                                Ok(tree) => {
                                    let mut preview = ui.new_child(
                                        egui::UiBuilder::new()
                                            .id_salt(("preview", index))
                                            .max_rect(preview_rect),
                                    );
                                    preview.set_clip_rect(preview_rect.intersect(ui.clip_rect()));
                                    let _ = tree_view::show(
                                        &mut preview,
                                        "preview",
                                        tree,
                                        &[],
                                        false,
                                        None,
                                    );
                                }
                                Err(error) => {
                                    ui.put(
                                        preview_rect,
                                        egui::Label::new(
                                            egui::RichText::new(error).color(Color32::LIGHT_RED),
                                        )
                                        .wrap(),
                                    );
                                }
                            }
                        }
                    });
                });
            let name = match browser.selected {
                Some(Selection::Tree(index)) if browser.entries[index].tree.is_ok() => {
                    Some(browser.entries[index].name.as_str())
                }
                Some(Selection::New)
                    if browser.mode == FileMode::Save && !browser.new_name.trim().is_empty() =>
                {
                    Some(browser.new_name.as_str())
                }
                _ => None,
            };
            if ui
                .add_enabled_ui(name.is_some(), |ui| {
                    ui.add_sized(
                        [160.0, 36.0],
                        egui::Button::new(match browser.mode {
                            FileMode::Save => "Save",
                            FileMode::Load => "Load",
                        }),
                    )
                })
                .inner
                .clicked()
                && let Some(name) = name
            {
                action = Some(match browser.mode {
                    FileMode::Save => FileAction::Save(name.into()),
                    FileMode::Load => FileAction::Load(name.into()),
                });
            }
        });
    if response.should_close() {
        Some(FileAction::Close)
    } else {
        action
    }
}

#[cfg(test)]
#[path = "file_browser_tests.rs"]
mod tests;
