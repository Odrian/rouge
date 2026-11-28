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
        "Tree battle — тестовый стенд",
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
            zoom: 0.85,
        }
    }

    fn reset(&mut self) {
        self.world = demo::world();
        self.rng = StdRng::seed_from_u64(self.seed);
        self.turns = 0;
    }

    fn controls(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let turn_label = match self.world.outcome() {
                Some(Outcome::PlayerWon) => "Победа".into(),
                Some(Outcome::PlayerLost) => "Поражение".into(),
                None if self.world.next_turn_is_player => format!("Ход {}: игрок", self.turns + 1),
                None => format!("Ход {}: противники", self.turns + 1),
            };
            if ui
                .add_enabled(
                    self.world.outcome().is_none(),
                    egui::Button::new(turn_label),
                )
                .clicked()
            {
                self.world.turn_with_rng(&mut self.rng);
                self.turns += 1;
            }

            if ui.button("Сброс").clicked() {
                self.reset();
            }

            if ui
                .button(format!("Seed: {}", self.seed))
                .on_hover_text("Выбрать случайный seed от 0 до 99 и начать бой заново.")
                .clicked()
            {
                self.seed = rand::random_range(0..=99);
                self.reset();
            }

            ui.add(egui::Slider::new(&mut self.zoom, 0.4..=1.5).text("Масштаб"));
        });
    }
}

impl eframe::App for Viewer {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Area::new(egui::Id::unique("controls"))
            .fade_in(false)
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -12.0))
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| self.controls(ui));
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(ui.visuals().panel_fill))
            .show(ui, |ui| {
                ui.columns(2, |columns| {
                    tree_view::show(&mut columns[0], "player", &self.world.player, self.zoom);
                    tree_view::show(&mut columns[1], "enemy", &self.world.enemy, self.zoom);
                });
            });
    }
}
