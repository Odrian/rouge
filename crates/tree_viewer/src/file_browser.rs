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
}

pub struct FileBrowser {
    pub player: bool,
    mode: FileMode,
    entries: Vec<Entry>,
    selected: Option<Selection>,
    scroll_to_selected: bool,
    new_name: String,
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
        new_name: name.into(),
        error,
    }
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
                FileMode::Save => "Сохранить дерево",
                FileMode::Load => "Загрузить дерево",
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
                            ui.label("Нет сохранённых деревьев");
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
                            let heading = if is_new {
                                "New"
                            } else {
                                &browser.entries[index].name
                            };
                            ui.put(
                                Rect::from_min_size(
                                    rect.min + egui::vec2(8.0, 4.0),
                                    egui::vec2(tile_width - 16.0, 26.0),
                                ),
                                egui::Label::new(egui::RichText::new(heading).size(16.0))
                                    .truncate(),
                            );
                            let mut preview_rect = rect.shrink(8.0);
                            preview_rect.min.y += 28.0;
                            if is_new {
                                let input = Rect::from_min_size(
                                    preview_rect.min,
                                    egui::vec2(preview_rect.width(), 26.0),
                                );
                                let response = ui.put(
                                    input,
                                    egui::TextEdit::singleline(&mut browser.new_name)
                                        .id(id.with("new_name"))
                                        .hint_text("Имя дерева")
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
                                preview_rect.min.y += 32.0;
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
                                    let _ =
                                        tree_view::show(&mut preview, "preview", tree, &[], false);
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
                            FileMode::Save => "Сохранить",
                            FileMode::Load => "Загрузить",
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
