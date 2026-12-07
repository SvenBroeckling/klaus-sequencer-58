//! Info-Fenster mit Splash.

use super::*;

impl KlausApp {
    pub(super) fn about_window(&mut self, ctx: &egui::Context) {
        if !self.about_open {
            return;
        }
        let mut open = self.about_open;
        let texture = &self.splash_texture;
        egui::Window::new("K.L.A.U.S. SEQUENCER 58")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .frame(egui::Frame::window(&ctx.style()).fill(Color32::from_rgb(9, 13, 15)))
            .show(ctx, |ui| {
                let width = 720.0_f32.min(ui.ctx().screen_rect().width() * 0.72);
                let size = egui::vec2(width, width / 16.0 * 9.0);
                ui.add(egui::Image::new(texture).fit_to_exact_size(size));
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.heading(RichText::new("K.L.A.U.S. Sequencer 58").color(Color32::WHITE));
                        ui.label(
                            RichText::new("Ketten-Looper für Arpeggien und unabhängige Steps")
                                .color(theme::MUTED),
                        );
                        ui.label(
                            RichText::new("Cosmic sequencing from somewhere near Berlin")
                                .color(theme::CYAN)
                                .italics(),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("v{} · PROTOTYPE", env!("CARGO_PKG_VERSION")))
                                .color(theme::MUTED),
                        );
                    });
                });
            });
        self.about_open = open;
    }
}
