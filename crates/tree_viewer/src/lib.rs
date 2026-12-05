#![allow(clippy::manual_string_new)]

mod demo;
mod file_browser;
mod node_editor;
mod tree_view;

#[cfg(test)]
mod main_tests;

use core::time::Duration;
use eframe::egui;
use rand::{SeedableRng as _, rngs::StdRng};
use tree_logic::{BranchMove, CreatureTree, Outcome, World, move_branch, storage};
use web_time::Instant;

const STEP_DELAY: Duration = Duration::from_millis(200);

/// Runs the desktop viewer with executable-relative file saves.
#[cfg(not(target_arch = "wasm32"))]
pub fn run_desktop() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([800.0, 500.0]),
        ..Default::default()
    };
    eframe::run_native(
        "BackpackTree battles",
        options,
        Box::new(|_| Ok(Box::new(Viewer::new()))),
    )
}

#[cfg(target_arch = "wasm32")]
mod web {
    use super::Viewer;
    use eframe::{
        wasm_bindgen::{self, JsCast as _, prelude::*},
        web_sys,
    };

    #[wasm_bindgen(start)]
    pub async fn start() -> Result<(), JsValue> {
        let document = web_sys::window()
            .and_then(|window| window.document())
            .ok_or_else(|| JsValue::from_str("Browser document is unavailable"))?;
        let canvas = document
            .get_element_by_id("battle")
            .ok_or_else(|| JsValue::from_str("Battle canvas is missing"))?
            .dyn_into::<web_sys::HtmlCanvasElement>()?;
        eframe::WebRunner::new()
            .start(
                canvas,
                eframe::WebOptions::default(),
                Box::new(|_| Ok(Box::new(Viewer::new()))),
            )
            .await?;
        if let Some(status) = document.get_element_by_id("status") {
            status.remove();
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FileMode {
    Save,
    Load,
}

enum BattleCommand {
    Step,
    PlayTurn,
    OpenFiles { player: bool, mode: FileMode },
}

struct Viewer {
    world: World,
    initial_player: CreatureTree,
    initial_enemy: CreatureTree,
    rng: StdRng,
    seed: u64,
    turns: u64,
    next_auto_step_at: Option<Instant>,
    file_browser: Option<file_browser::FileBrowser>,
    moving: Option<tree_view::Moving>,
}

impl Viewer {
    fn new() -> Self {
        let seed = 1;
        let world = demo::world();
        Self {
            initial_player: world.player.clone(),
            initial_enemy: world.enemy.clone(),
            world,
            rng: StdRng::seed_from_u64(seed),
            seed,
            turns: 0,
            next_auto_step_at: None,
            file_browser: None,
            moving: None,
        }
    }

    fn reset(&mut self) {
        self.world = World::new(self.initial_player.clone(), self.initial_enemy.clone());
        self.rng = StdRng::seed_from_u64(self.seed);
        self.turns = 0;
        self.next_auto_step_at = None;
        self.file_browser = None;
        self.moving = None;
    }

    fn apply_branch_move(&mut self, movement: BranchMove) {
        if self.world.turn_in_progress()
            || self.next_auto_step_at.is_some()
            || self.file_browser.is_some()
        {
            return;
        }
        let (mut player, mut enemy) = (self.world.player.clone(), self.world.enemy.clone());
        let (mut initial_player, mut initial_enemy) =
            (self.initial_player.clone(), self.initial_enemy.clone());
        if move_branch(&mut player, &mut enemy, movement).is_some()
            && move_branch(&mut initial_player, &mut initial_enemy, movement).is_some()
        {
            self.world.player = player;
            self.world.enemy = enemy;
            self.initial_player = initial_player;
            self.initial_enemy = initial_enemy;
        }
    }

    fn apply_edits(&mut self, player: bool, edits: &[node_editor::Edit]) {
        if self.world.turn_in_progress() || self.next_auto_step_at.is_some() {
            return;
        }
        let (current, initial) = if player {
            (&mut self.world.player, &mut self.initial_player)
        } else {
            (&mut self.world.enemy, &mut self.initial_enemy)
        };
        node_editor::apply(current, edits);
        node_editor::apply(initial, edits);
    }

    fn apply_file_action(&mut self, action: file_browser::FileAction) {
        let Some(browser) = &mut self.file_browser else {
            return;
        };
        if action == file_browser::FileAction::Close {
            self.file_browser = None;
            return;
        }
        if self.world.turn_in_progress() || self.next_auto_step_at.is_some() {
            browser.error = Some("End turn to save/load tree".into());
            return;
        }
        let (current, initial) = if browser.player {
            (&mut self.world.player, &mut self.initial_player)
        } else {
            (&mut self.world.enemy, &mut self.initial_enemy)
        };
        let result = match action {
            file_browser::FileAction::Save(name) => {
                let mut saved = initial.clone();
                saved.name = name;
                storage::save_tree(&saved.name, &saved).map(|()| {
                    current.name.clone_from(&saved.name);
                    initial.name = saved.name;
                })
            }
            file_browser::FileAction::Load(name) => storage::load_tree(&name).map(|loaded| {
                *current = loaded.clone();
                *initial = loaded;
            }),
            file_browser::FileAction::Delete(name) => {
                browser.error = file_browser::delete(browser, &name)
                    .err()
                    .map(|error| error.to_string());
                return;
            }
            file_browser::FileAction::Close => unreachable!(),
        };
        match result {
            Ok(()) => self.file_browser = None,
            Err(error) => browser.error = Some(error.to_string()),
        }
    }

    fn step(&mut self) {
        match self.world.step_with_rng(&mut self.rng) {
            Some(step) => {
                if step.turn_finished {
                    self.turns += 1;
                    self.next_auto_step_at = None;
                }
            }
            None => self.next_auto_step_at = None,
        }
    }

    fn play_turn(&mut self, now: Instant) {
        if self.next_auto_step_at.is_none() && self.world.outcome().is_none() {
            self.next_auto_step_at = Some(now + STEP_DELAY);
        }
    }

    fn advance_playback(&mut self, now: Instant) {
        if let Some(deadline) = self.next_auto_step_at
            && now >= deadline
        {
            self.step();
            // Never catch up with several steps in one frame: each node must be visible.
            if self.next_auto_step_at.is_some() {
                self.next_auto_step_at = Some(now + STEP_DELAY);
            }
        }
    }

    fn tree_name(&mut self, ui: &mut egui::Ui, player: bool) {
        let editable = !self.world.turn_in_progress() && self.next_auto_step_at.is_none();
        let (current, initial) = if player {
            (&mut self.world.player, &mut self.initial_player)
        } else {
            (&mut self.world.enemy, &mut self.initial_enemy)
        };
        ui.add_enabled_ui(editable, |ui| {
            let (header, _) = ui
                .allocate_exact_size(egui::vec2(ui.available_width(), 36.0), egui::Sense::hover());
            let name_rect = header.shrink2(egui::vec2(12.0, 0.0));
            let id = ui.scope_id().with(("tree_name", player));
            let mut buffer = ui
                .ctx()
                .data_mut(|data| data.get_temp::<String>(id))
                .unwrap_or_else(|| current.name.clone());
            let cancel = ui.input(|input| input.key_pressed(egui::Key::Escape));
            let response = ui.put(
                name_rect,
                egui::TextEdit::singleline(&mut buffer)
                    .id(id)
                    .font(egui::FontId::proportional(24.0))
                    .align(egui::Align2::CENTER_CENTER)
                    .hint_text("No name")
                    .margin(0)
                    .frame(egui::Frame::NONE),
            );
            if response.lost_focus() || (response.has_focus() && cancel) {
                if editable && !cancel {
                    current.name.clone_from(&buffer);
                    initial.name = buffer;
                }
                ui.ctx().data_mut(|data| data.remove::<String>(id));
                response.surrender_focus();
                ui.ctx().request_repaint();
            } else if response.has_focus() {
                ui.ctx().data_mut(|data| data.insert_temp(id, buffer));
            }
        });
    }

    fn controls(&mut self, ui: &mut egui::Ui) -> Option<BattleCommand> {
        let mut command = None;
        let button_height = 36.0;
        let vertical_padding = 11.0;
        let [step_width, turn_width, reset_width, seed_width] = [72.0, 174.0, 72.0, 96.0];
        let file_width = 64.0;
        let width = ui.available_width();
        let spacing = ui.spacing().item_spacing.x;
        let battle_width = spacing.mul_add(3.0, step_width + turn_width + reset_width + seed_width);
        let file_group_width = 2.0_f32.mul_add(file_width, spacing);
        let side_center = (width - spacing) / 4.0;
        let stacked = side_center + file_group_width / 2.0 + spacing > (width - battle_width) / 2.0;
        let file_offset_y = if stacked {
            button_height + spacing
        } else {
            0.0
        };
        let toolbar_height = 2.0_f32.mul_add(vertical_padding, button_height + file_offset_y);
        let (toolbar, _) =
            ui.allocate_exact_size(egui::vec2(width, toolbar_height), egui::Sense::hover());
        let battle_center = egui::pos2(
            toolbar.center().x,
            toolbar.top() + vertical_padding + button_height / 2.0,
        );
        let battle_rect =
            egui::Rect::from_center_size(battle_center, egui::vec2(battle_width, button_height));
        let outcome = self.world.outcome();
        let can_step = outcome.is_none() && self.next_auto_step_at.is_none();
        ui.scope_builder(egui::UiBuilder::new().max_rect(battle_rect), |ui| {
            ui.style_mut().override_font_id = Some(egui::FontId::proportional(18.0));
            ui.horizontal(|ui| {
                ui.add_enabled_ui(can_step, |ui| {
                    if ui
                        .add_sized([step_width, button_height], egui::Button::new("Step"))
                        .clicked()
                    {
                        command = Some(BattleCommand::Step);
                    }

                    let turn_label = match outcome {
                        Some(_) => "end".into(),
                        None if self.world.next_turn_is_player => {
                            format!("Turn {}: player", self.turns + 1)
                        }
                        None => format!("Turn {}: enemy", self.turns + 1),
                    };
                    if ui
                        .add_sized(
                            [turn_width, button_height],
                            egui::Button::new(turn_label).truncate(),
                        )
                        .clicked()
                    {
                        command = Some(BattleCommand::PlayTurn);
                    }
                });

                if ui
                    .add_sized([reset_width, button_height], egui::Button::new("Reset"))
                    .clicked()
                {
                    self.reset();
                }

                if ui
                    .add_sized(
                        [seed_width, button_height],
                        egui::Button::new(format!("Seed: {}", self.seed)),
                    )
                    .on_hover_text("Select random seed from [0, 99] and restart")
                    .clicked()
                {
                    self.seed = rand::random_range(0..=99);
                    self.reset();
                }
            });
        });

        let editable = !self.world.turn_in_progress() && self.next_auto_step_at.is_none();
        for (player, center_x) in [
            (true, toolbar.left() + side_center),
            (false, toolbar.right() - side_center),
        ] {
            let mut files_ui = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt(("files", player))
                    .max_rect(toolbar),
            );
            files_ui.style_mut().override_font_id = Some(egui::FontId::proportional(18.0));
            files_ui.add_enabled_ui(editable, |ui| {
                let save_rect = egui::Rect::from_center_size(
                    egui::pos2(
                        center_x - file_width / 2.0 - spacing / 2.0,
                        battle_center.y + file_offset_y,
                    ),
                    egui::vec2(file_width, button_height),
                );
                let load_rect = save_rect.translate(egui::vec2(file_width + spacing, 0.0));
                for (rect, label, mode) in [
                    (save_rect, "Save", FileMode::Save),
                    (load_rect, "Load", FileMode::Load),
                ] {
                    if ui.put(rect, egui::Button::new(label)).clicked() {
                        command = Some(BattleCommand::OpenFiles { player, mode });
                    }
                }
            });
        }
        ui.advance_cursor_after_rect(toolbar);
        command
    }
}

impl eframe::App for Viewer {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

impl Viewer {
    fn show(&mut self, ui: &mut egui::Ui) {
        let now = Instant::now();
        self.advance_playback(now);

        if let Some(deadline) = self.next_auto_step_at {
            ui.ctx()
                .request_repaint_after(deadline.saturating_duration_since(Instant::now()));
        }

        let mut command = None;
        let mut player_edits = Vec::new();
        let mut enemy_edits = Vec::new();
        let mut picked_up = None;
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(ui.visuals().panel_fill))
            .show(ui, |ui| {
                if self.file_browser.is_some() {
                    ui.disable();
                }
                command = ui
                    .add_enabled_ui(self.moving.is_none(), |ui| self.controls(ui))
                    .inner;
                ui.separator();
                let next_path = self.world.next_step_path();
                let editable = !self.world.turn_in_progress() && self.next_auto_step_at.is_none();
                ui.columns(2, |columns| {
                    columns[0].add_enabled_ui(self.moving.is_none(), |ui| self.tree_name(ui, true));
                    columns[1]
                        .add_enabled_ui(self.moving.is_none(), |ui| self.tree_name(ui, false));
                    if let Some(moving) = &mut self.moving {
                        tree_view::show_moving(
                            columns,
                            &self.world.player,
                            &self.world.enemy,
                            moving,
                        );
                        return;
                    }
                    let player_response = tree_view::show(
                        &mut columns[0],
                        "player",
                        &self.world.player,
                        if self.world.next_turn_is_player {
                            &next_path
                        } else {
                            &[]
                        },
                        editable,
                        None,
                    );
                    let enemy_response = tree_view::show(
                        &mut columns[1],
                        "enemy",
                        &self.world.enemy,
                        if self.world.next_turn_is_player {
                            &[]
                        } else {
                            &next_path
                        },
                        editable,
                        None,
                    );
                    player_edits = player_response.edits;
                    enemy_edits = enemy_response.edits;
                    picked_up = player_response
                        .picked_up
                        .map(|node| (true, node))
                        .or_else(|| enemy_response.picked_up.map(|node| (false, node)));
                });
            });

        if !player_edits.is_empty() || !enemy_edits.is_empty() {
            self.apply_edits(true, &player_edits);
            self.apply_edits(false, &enemy_edits);
            ui.ctx().request_repaint();
        }

        let cancel = ui.input(|input| input.key_pressed(egui::Key::Escape));
        let clicked = ui.input(|input| input.pointer.primary_clicked());
        if self.moving.is_some() && (cancel || clicked) {
            let target = self.moving.take().and_then(|moving| moving.target);
            if !cancel && let Some(target) = target {
                self.apply_branch_move(target);
            }
            ui.ctx().request_repaint();
        } else if let Some((from_player, node)) = picked_up {
            self.moving = Some(tree_view::Moving {
                from_player,
                node,
                target: None,
                pointer: None,
            });
            ui.ctx().request_repaint();
        }

        // Commit inline edits before starting a turn or opening the file table.
        if let Some(command) = command {
            match command {
                BattleCommand::Step => self.step(),
                BattleCommand::PlayTurn => self.play_turn(Instant::now()),
                BattleCommand::OpenFiles { player, mode } => {
                    if !self.world.turn_in_progress() && self.next_auto_step_at.is_none() {
                        let tree = if player {
                            &self.initial_player
                        } else {
                            &self.initial_enemy
                        };
                        self.file_browser = Some(file_browser::open(player, mode, &tree.name));
                    }
                }
            }
            ui.ctx().request_repaint();
        }

        if self.file_browser.is_none()
            && self.moving.is_none()
            && let Some(outcome) = self.world.outcome()
        {
            let text = match outcome {
                Outcome::PlayerWon => "Player won",
                Outcome::PlayerLost => "Enemy won",
            };
            ui.ctx()
                .layer_painter(egui::LayerId::new(
                    egui::Order::Foreground,
                    egui::Id::unique("battle_result"),
                ))
                .text(
                    ui.ctx().content_rect().center(),
                    egui::Align2::CENTER_CENTER,
                    text,
                    egui::FontId::proportional(64.0),
                    egui::Color32::from_white_alpha(128),
                );
        }

        if let Some(browser) = &mut self.file_browser {
            let tree = if browser.player {
                &self.initial_player
            } else {
                &self.initial_enemy
            };
            if let Some(action) = file_browser::show(ui.ctx(), browser, tree) {
                self.apply_file_action(action);
                ui.ctx().request_repaint();
            }
        }
    }
}
