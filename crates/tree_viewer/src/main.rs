mod demo;
mod node_editor;
mod tree_view;

#[cfg(test)]
mod main_tests;

use core::time::Duration;
use eframe::egui;
use rand::{SeedableRng as _, rngs::StdRng};
use std::time::Instant;
use tree_logic::{CreatureTree, Outcome, World};

const STEP_DELAY: Duration = Duration::from_millis(200);

fn main() -> eframe::Result {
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

enum BattleCommand {
    Step,
    PlayTurn,
}

struct Viewer {
    world: World,
    initial_player: CreatureTree,
    initial_enemy: CreatureTree,
    rng: StdRng,
    seed: u64,
    turns: u64,
    zoom: f32,
    next_auto_step_at: Option<Instant>,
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
            zoom: 1.0,
            next_auto_step_at: None,
        }
    }

    fn reset(&mut self) {
        self.world = World::new(self.initial_player.clone(), self.initial_enemy.clone());
        self.rng = StdRng::seed_from_u64(self.seed);
        self.turns = 0;
        self.next_auto_step_at = None;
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
        for edit in edits {
            node_editor::apply(current, edit);
            node_editor::apply(initial, edit);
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

    fn controls(&mut self, ui: &mut egui::Ui) -> Option<BattleCommand> {
        let mut command = None;
        ui.set_width(652.0);
        ui.horizontal(|ui| {
            if ui
                .add_enabled_ui(
                    self.world.outcome().is_none() && self.next_auto_step_at.is_none(),
                    |ui| ui.add_sized([64.0, 26.0], egui::Button::new("Step")),
                )
                .inner
                .clicked()
            {
                command = Some(BattleCommand::Step);
            }

            let turn_label = match self.world.outcome() {
                Some(_) => "end".into(),
                None if self.world.next_turn_is_player => {
                    format!("Turn {}: player", self.turns + 1)
                }
                None => format!("Turn {}: enemy", self.turns + 1),
            };
            if ui
                .add_enabled_ui(
                    self.world.outcome().is_none() && self.next_auto_step_at.is_none(),
                    |ui| ui.add_sized([170.0, 26.0], egui::Button::new(turn_label).truncate()),
                )
                .inner
                .clicked()
            {
                command = Some(BattleCommand::PlayTurn);
            }

            if ui
                .add_sized([64.0, 26.0], egui::Button::new("Сброс"))
                .clicked()
            {
                self.reset();
            }

            if ui
                .add_sized(
                    [84.0, 26.0],
                    egui::Button::new(format!("Seed: {}", self.seed)),
                )
                .on_hover_text("Select random seed from [0, 99] and restart")
                .clicked()
            {
                self.seed = rand::random_range(0..=99);
                self.reset();
            }

            ui.add(
                egui::Slider::new(&mut self.zoom, 0.4..=1.5)
                    .fixed_decimals(2)
                    .text("Масштаб"),
            );
        });
        command
    }
}

impl eframe::App for Viewer {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let now = Instant::now();
        self.advance_playback(now);

        let controls = egui::Area::new(egui::Id::unique("controls"))
            .fade_in(false)
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 12.0))
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style())
                    .show(ui, |ui| self.controls(ui))
                    .inner
            });

        if let Some(deadline) = self.next_auto_step_at {
            ui.ctx()
                .request_repaint_after(deadline.saturating_duration_since(Instant::now()));
        }

        let next_path = self.world.next_step_path();
        let editable = !self.world.turn_in_progress() && self.next_auto_step_at.is_none();
        let mut player_edits = Vec::new();
        let mut enemy_edits = Vec::new();
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(ui.visuals().panel_fill))
            .show(ui, |ui| {
                ui.add_space(controls.response.rect.height() * 2.0);
                ui.columns(2, |columns| {
                    player_edits = tree_view::show(
                        &mut columns[0],
                        "player",
                        &self.world.player,
                        self.zoom,
                        if self.world.next_turn_is_player {
                            &next_path
                        } else {
                            &[]
                        },
                        editable,
                    );
                    enemy_edits = tree_view::show(
                        &mut columns[1],
                        "enemy",
                        &self.world.enemy,
                        self.zoom,
                        if self.world.next_turn_is_player {
                            &[]
                        } else {
                            &next_path
                        },
                        editable,
                    );
                });
            });

        if !player_edits.is_empty() || !enemy_edits.is_empty() {
            self.apply_edits(true, &player_edits);
            self.apply_edits(false, &enemy_edits);
            ui.ctx().request_repaint();
        }

        // Commit inline numeric edits before starting a turn on the same click.
        if let Some(command) = controls.inner {
            match command {
                BattleCommand::Step => self.step(),
                BattleCommand::PlayTurn => self.play_turn(Instant::now()),
            }
            ui.ctx().request_repaint();
        }

        if let Some(outcome) = self.world.outcome() {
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
    }
}
