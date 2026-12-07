//! Composer-Arbeitsbereich mit Clip-Bibliothek, Fahrplan und Export.

use super::*;

impl KlausApp {
    pub(super) fn composer_window(&mut self, ctx: &egui::Context) {
        if !self.composer_open {
            return;
        }
        let mut open = self.composer_open;
        let takes: Vec<(usize, String)> = self
            .project
            .performance_takes
            .iter()
            .map(|take| (take.id, take.name.clone()))
            .collect();
        let scenes: Vec<(usize, String)> = self
            .project
            .scenes
            .iter()
            .map(|scene| (scene.id, scene.name.clone()))
            .collect();
        let clips = self.project.song_clips.clone();
        let mut add_source = None;
        let mut select_clip = self.selected_song_clip;
        let mut move_left = false;
        let mut move_right = false;
        let mut duplicate = false;
        let mut remove = false;
        let mut toggle_fullscreen = false;
        let mut play_song = false;
        let mut stop_song = false;
        let mut export_midi = false;

        egui::Window::new("K.L.A.U.S. COMPOSER")
            .open(&mut open)
            .default_width(1120.0)
            .default_height(650.0)
            .resizable(true)
            .frame(egui::Frame::window(&ctx.style()).fill(Color32::from_rgb(8, 13, 17)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(RichText::new("SONG-ARRANGEMENT").color(theme::ORANGE));
                    ui.label(
                        RichText::new(format!(
                            "{} CLIPS · {} TAKTE",
                            clips.len(),
                            self.project.song_length_pulses().div_ceil(96)
                        ))
                        .color(theme::MUTED),
                    );
                    if ui
                        .add_enabled(!clips.is_empty(), egui::Button::new("SONG PLAY"))
                        .clicked()
                    {
                        play_song = true;
                    }
                    if ui
                        .add_enabled(self.transport.song_playback_active, egui::Button::new("STOPP"))
                        .clicked()
                    {
                        stop_song = true;
                    }
                    if ui
                        .add_enabled(!clips.is_empty(), egui::Button::new("MIDI EXPORT"))
                        .clicked()
                    {
                        export_midi = true;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .button(if self.composer_fullscreen {
                                "FENSTER"
                            } else {
                                "VOLLBILD"
                            })
                            .clicked()
                        {
                            toggle_fullscreen = true;
                        }
                    });
                });
                ui.label(
                    RichText::new(
                        "Takes und Szenen werden nicht destruktiv als lineare Clips angeordnet.",
                    )
                    .color(theme::MUTED),
                );
                ui.separator();

                ui.columns(2, |columns| {
                    columns[0].set_width(245.0);
                    columns[0].heading(RichText::new("BIBLIOTHEK").color(theme::CYAN));
                    columns[0].label(RichText::new("PERFORMANCE-TAKES").color(theme::MUTED));
                    egui::ScrollArea::vertical()
                        .id_salt("composer_library")
                        .max_height(230.0)
                        .show(&mut columns[0], |ui| {
                            for (id, name) in &takes {
                                if ui
                                    .add_sized(
                                        [225.0, 34.0],
                                        egui::Button::new(format!("+ TAKE · {name}")),
                                    )
                                    .clicked()
                                {
                                    add_source = Some(SongClipSource::Take { take_id: *id });
                                }
                            }
                            ui.separator();
                            ui.label(RichText::new("SZENEN").color(theme::MUTED));
                            for (id, name) in &scenes {
                                if ui
                                    .add_sized(
                                        [225.0, 34.0],
                                        egui::Button::new(format!("+ SZENE · {name}")),
                                    )
                                    .clicked()
                                {
                                    add_source = Some(SongClipSource::Scene { scene_id: *id });
                                }
                            }
                        });

                    columns[1].heading(RichText::new("FAHRPLAN").color(theme::ORANGE));
                    egui::ScrollArea::horizontal()
                        .id_salt("composer_arrangement")
                        .show(&mut columns[1], |ui| {
                            ui.horizontal(|ui| {
                                for (index, clip) in clips.iter().enumerate() {
                                    let color = match clip.color_index % 4 {
                                        0 => theme::CYAN,
                                        1 => theme::ORANGE,
                                        2 => theme::VIOLET,
                                        _ => theme::ACID,
                                    };
                                    let width = (f32::from(clip.bars) * 20.0)
                                        .clamp(110.0, 300.0);
                                    let source = match clip.source {
                                        SongClipSource::Take { .. } => "TAKE",
                                        SongClipSource::Scene { .. } => "SZENE",
                                    };
                                    let response = ui.add_sized(
                                        [width, 88.0],
                                        egui::Button::new(
                                            RichText::new(format!(
                                                "{source}\n{}\n{} TAKTE x {}",
                                                clip.name, clip.bars, clip.repeats
                                            ))
                                            .color(Color32::WHITE),
                                        )
                                        .fill(color.gamma_multiply(0.28))
                                        .stroke(Stroke::new(
                                            if select_clip == Some(index) { 3.0_f32 } else { 1.0_f32 },
                                            color,
                                        )),
                                    );
                                    if response.clicked() {
                                        select_clip = Some(index);
                                    }
                                }
                                if clips.is_empty() {
                                    ui.add_sized(
                                        [460.0, 88.0],
                                        egui::Label::new(
                                            RichText::new(
                                                "TAKE ODER SZENE AUS DER BIBLIOTHEK EINFÜGEN",
                                            )
                                            .color(theme::MUTED),
                                        ),
                                    );
                                }
                            });
                        });

                    columns[1].separator();
                    if let Some(index) = select_clip
                        && let Some(clip) = self.project.song_clips.get_mut(index)
                    {
                        columns[1].heading(RichText::new("CLIP-INSPECTOR").color(theme::CYAN));
                        columns[1].horizontal_wrapped(|ui| {
                            ui.label("NAME");
                            ui.add(
                                egui::TextEdit::singleline(&mut clip.name).desired_width(180.0),
                            );
                            ui.label("TAKTE");
                            ui.add(egui::DragValue::new(&mut clip.bars).range(1..=256));
                            ui.label("WIEDERHOLUNGEN");
                            ui.add(egui::DragValue::new(&mut clip.repeats).range(1..=32));
                            ui.label("TRANSPOSE");
                            ui.add(egui::DragValue::new(&mut clip.transpose).range(-24..=24));
                        });
                        columns[1].horizontal_wrapped(|ui| {
                            ui.label("ÜBERGANG");
                            ui.selectable_value(
                                &mut clip.transition,
                                ClipTransition::Legato,
                                "LEGATO",
                            );
                            ui.selectable_value(
                                &mut clip.transition,
                                ClipTransition::Restart,
                                "NEUSTART",
                            );
                            if ui.button("NACH LINKS").clicked() {
                                move_left = true;
                            }
                            if ui.button("NACH RECHTS").clicked() {
                                move_right = true;
                            }
                            if ui.button("DUPLIZIEREN").clicked() {
                                duplicate = true;
                            }
                            if ui.button("LÖSCHEN").clicked() {
                                remove = true;
                            }
                        });
                        columns[1].label(
                            RichText::new(
                                "Transposition wirkt ausschließlich auf Melodie-Ketten; Drums bleiben standhaft.",
                            )
                            .color(theme::MUTED)
                            .size(9.0),
                        );
                    }
                });
            });

        self.composer_open = open;
        self.selected_song_clip = select_clip;
        if let Some(source) = add_source {
            self.selected_song_clip = Some(self.project.add_song_clip(source));
        }
        if let Some(index) = self.selected_song_clip {
            if move_left && index > 0 {
                self.project.song_clips.swap(index, index - 1);
                self.selected_song_clip = Some(index - 1);
            } else if move_right && index + 1 < self.project.song_clips.len() {
                self.project.song_clips.swap(index, index + 1);
                self.selected_song_clip = Some(index + 1);
            } else if duplicate && index < self.project.song_clips.len() {
                let mut copy = self.project.song_clips[index].clone();
                copy.id = self
                    .project
                    .song_clips
                    .iter()
                    .map(|clip| clip.id)
                    .max()
                    .map_or(0, |id| id + 1);
                copy.name = format!("{} KOPIE", copy.name);
                self.project.song_clips.insert(index + 1, copy);
                self.selected_song_clip = Some(index + 1);
            } else if remove && index < self.project.song_clips.len() {
                self.project.song_clips.remove(index);
                self.selected_song_clip = (!self.project.song_clips.is_empty())
                    .then_some(index.min(self.project.song_clips.len() - 1));
            }
        }
        if toggle_fullscreen {
            self.composer_fullscreen = !self.composer_fullscreen;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.composer_fullscreen));
        }
        if play_song {
            self.start_song_playback();
        }
        if stop_song {
            self.stop_transport();
        }
        if export_midi
            && let Some(path) = rfd::FileDialog::new()
                .add_filter("Standard MIDI File", &["mid"])
                .set_file_name(format!("{}.mid", self.project.title))
                .save_file()
        {
            self.save_status = match export_song(&self.project, &path) {
                Ok(()) => format!("MIDI TYPE 1 GEPRÜFT + EXPORTIERT · {}", path.display()),
                Err(error) => format!("MIDI-EXPORTFEHLER · {error}"),
            };
        }
    }
}
