//! Bedienaktionen für den Transport; leiten seine Ausgaben an den MIDI-Dienst weiter.

use super::*;

impl KlausApp {
    /// Leitet die gesammelten Transportausgaben an den MIDI-Dienst weiter.
    pub(super) fn flush_transport(&mut self) {
        for output in self.transport.take_outputs() {
            match output {
                TransportOutput::Panic { .. } => self.midi.panic(),
                TransportOutput::Realtime { status, .. } => {
                    self.midi.schedule_realtime(Instant::now(), status);
                }
                TransportOutput::ControlChange {
                    channel,
                    controller,
                    value,
                    ..
                } => {
                    self.midi
                        .schedule(Instant::now(), control_change(channel, controller, value));
                }
            }
        }
    }

    pub(super) fn record_performance_action(&mut self, action: PerformanceAction) {
        self.transport
            .record_performance_action(&mut self.project, action);
    }

    pub(super) fn set_live_skip(&mut self, lane: usize, step: usize, enabled: bool) {
        self.transport
            .set_live_skip(&mut self.project, lane, step, enabled);
    }

    pub(super) fn clear_live_skips_recorded(&mut self) {
        self.transport.clear_live_skips_recorded(&mut self.project);
    }

    pub(super) fn start_performance_playback(&mut self) {
        self.transport.start_performance_playback(&mut self.project);
        self.flush_transport();
    }

    pub(super) fn start_song_playback_at(&mut self, pulse: u64) {
        self.transport
            .start_song_playback_at(&mut self.project, pulse);
        self.flush_transport();
    }

    pub(super) fn start_song_playback(&mut self) {
        self.transport.start_song_playback(&mut self.project);
        self.flush_transport();
    }

    pub(super) fn start_scene_timeline_playback(&mut self) {
        self.transport
            .start_scene_timeline_playback(&mut self.project);
        self.flush_transport();
    }

    pub(super) fn stop_performance_playback(&mut self) {
        self.transport.stop_performance_playback();
        self.flush_transport();
    }

    pub(super) fn request_scene(&mut self, scene_index: usize) {
        self.transport.request_scene(&mut self.project, scene_index);
        self.flush_transport();
    }

    pub(super) fn toggle_transport(&mut self) {
        self.transport.toggle_transport(&mut self.project);
        self.flush_transport();
    }

    pub(super) fn stop_transport(&mut self) {
        self.transport.stop_transport(&mut self.project);
        self.flush_transport();
    }
}
