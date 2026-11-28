mod demo;
mod tree_view;

use eframe::egui;
use rand::{SeedableRng as _, rngs::StdRng};
use tree_logic::{Outcome, World};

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

struct Viewer {
    world: World,
    rng: StdRng,
    seed: u64,
    turns: u64,
    zoom: f32,
}

impl Viewer {
    fn new() -> Self {
        let seed = 1;
        Self {
            world: demo::world(),
            rng: StdRng::seed_from_u64(seed),
            seed,
            turns: 0,
            zoom: 1.0,
        }
    }

    fn reset(&mut self) {
        self.world = demo::world();
        self.rng = StdRng::seed_from_u64(self.seed);
        self.turns = 0;
    }

    fn controls(&mut self, ui: &mut egui::Ui) {
        ui.set_width(652.0);
        ui.horizontal(|ui| {
            if ui
                .add_enabled_ui(self.world.outcome().is_none(), |ui| {
                    ui.add_sized([64.0, 26.0], egui::Button::new("Step"))
                })
                .inner
                .clicked()
            {
                if let Some(step) = self.world.step_with_rng(&mut self.rng)
                    && step.turn_finished
                {
                    self.turns += 1;
                }
                ui.ctx().request_repaint();
            }

            let turn_label = match self.world.outcome() {
                Some(_) => "end".into(),
                None if self.world.next_turn_is_player => {
                    format!("Turn {}: player", self.turns + 1)
                }
                None => format!("Turn {}: enemy", self.turns + 1),
            };
            if ui
                .add_enabled_ui(self.world.outcome().is_none(), |ui| {
                    ui.add_sized([170.0, 26.0], egui::Button::new(turn_label).truncate())
                })
                .inner
                .clicked()
            {
                self.world.turn_with_rng(&mut self.rng);
                self.turns += 1;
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
    }
}

impl eframe::App for Viewer {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let controls = egui::Area::new(egui::Id::unique("controls"))
            .fade_in(false)
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 12.0))
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| self.controls(ui));
            });

        let next_path = self.world.next_step_path();
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(ui.visuals().panel_fill))
            .show(ui, |ui| {
                ui.add_space(controls.response.rect.height() * 2.0);
                ui.columns(2, |columns| {
                    tree_view::show(
                        &mut columns[0],
                        "player",
                        &self.world.player,
                        self.zoom,
                        if self.world.next_turn_is_player {
                            &next_path
                        } else {
                            &[]
                        },
                    );
                    tree_view::show(
                        &mut columns[1],
                        "enemy",
                        &self.world.enemy,
                        self.zoom,
                        if self.world.next_turn_is_player {
                            &[]
                        } else {
                            &next_path
                        },
                    );
                });
            });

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
