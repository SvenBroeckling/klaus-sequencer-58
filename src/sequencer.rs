//! Eigener Sequencer-Thread mit Vorausplanung.
//!
//! Der Thread wacht etwa jede Millisekunde auf und plant alle Noten, Clock-Pulse
//! und Panic-Nachrichten, die in den nächsten [`LOOKAHEAD`] fällig werden. Jede
//! Nachricht erhält dabei ihren exakten Zeitpunkt; der MIDI-Worker sendet sie
//! dann pünktlich. Wie oft die Oberfläche neu zeichnet, spielt für das Timing
//! keine Rolle mehr.
//!
//! Projekt und Transport liegen in einem [`SequencerCore`] hinter einem Mutex.
//! Die Oberfläche holt sich beides für die Dauer eines Frames und gibt es danach
//! zurück. Solange ein Frame kürzer ist als die Vorausplanung, bleibt das hörbare
//! Timing davon unberührt.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::engine::{StepTrigger, division_seconds, probability_hits};
use crate::midi::{MidiSender, note_off, note_on};
use crate::model::{LaneKind, MidiClockMode, Project, StepState};
use crate::transport::{Transport, TransportOutput};

/// Wie weit der Sequencer in die Zukunft plant.
pub const LOOKAHEAD: Duration = Duration::from_millis(25);
/// Wie oft der Sequencer-Thread aufwacht.
pub const TICK: Duration = Duration::from_millis(1);
/// Noten, die mehr als diese Zeit zu spät wären, werden verworfen statt nachgeholt.
pub const LATE_TOLERANCE: Duration = Duration::from_millis(5);

/// Seed für die Step-Probability; identisch mit Live-Engine und MIDI-Export.
const PROBABILITY_SEED: u64 = 58;

/// Gemeinsamer Zustand von Oberfläche und Sequencer-Thread.
#[derive(Debug)]
pub struct SequencerCore {
    pub project: Project,
    pub transport: Transport,
    /// Bis hierhin ist bereits geplant; `None`, solange der Transport steht.
    scheduled_until: Option<Instant>,
    /// Im Follower-Modus vergangene Musikzeit, die der Arpeggiator noch abholen muss.
    pub follower_seconds: f64,
    /// Anzahl der Noten, die nach einer Blockade zu spät gewesen wären.
    pub late_notes_dropped: u64,
}

impl SequencerCore {
    pub fn new(project: Project, transport: Transport) -> Self {
        Self {
            project,
            transport,
            scheduled_until: None,
            follower_seconds: 0.0,
            late_notes_dropped: 0,
        }
    }
}

pub type SharedCore = Arc<Mutex<SequencerCore>>;

/// Sperrt den gemeinsamen Zustand; ein vergifteter Mutex wird weiterverwendet,
/// damit eine Panik in der Oberfläche nicht auch die Wiedergabe beendet.
pub fn lock(core: &SharedCore) -> MutexGuard<'_, SequencerCore> {
    core.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Eine geplante MIDI-Ausgabe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlannedMidi {
    Message {
        at: Instant,
        data: [u8; 3],
        len: u8,
    },
    /// All Notes Off und All Sound Off auf allen Kanälen zum Zeitpunkt `at`.
    Panic {
        at: Instant,
    },
}

impl PlannedMidi {
    pub fn at(self) -> Instant {
        match self {
            Self::Message { at, .. } | Self::Panic { at } => at,
        }
    }
}

/// Plant alles, was bis `now + LOOKAHEAD` fällig wird.
///
/// Die Funktion ist rein: Sie liest keine Uhr und sendet nichts. Dadurch lässt
/// sich das Timing ohne Thread und ohne MIDI-Gerät exakt testen.
pub fn plan(core: &mut SequencerCore, now: Instant) -> Vec<PlannedMidi> {
    let mut planned = Vec::new();
    if !core.transport.engine.playing {
        core.scheduled_until = None;
        return planned;
    }

    if core.project.midi_clock_mode == MidiClockMode::Follower {
        // Externe Clock lässt sich nicht vorhersagen: alles gilt ab sofort.
        core.scheduled_until = None;
        let seconds = core.transport.advance_clock(&mut core.project, 0.0);
        core.follower_seconds += seconds;
        push_transport_outputs(&mut core.transport, now, now, &mut planned);
        let triggers =
            core.transport
                .engine
                .update(&core.project, &core.transport.live_skips, seconds);
        for trigger in &triggers {
            push_step(&core.project, &core.transport, trigger, now, &mut planned);
        }
        return planned;
    }

    // Ein frischer Start beginnt jetzt, auch wenn noch eine alte Planung lief
    // (Stop und Start im selben Frame, etwa beim Start eines Songs).
    let window_start = if core.transport.engine.is_starting() {
        now
    } else {
        core.scheduled_until.unwrap_or(now)
    };
    let window_end = now + LOOKAHEAD;
    if window_end <= window_start {
        return planned;
    }
    let delta = (window_end - window_start).as_secs_f64();

    core.transport.advance_clock(&mut core.project, delta);
    push_transport_outputs(&mut core.transport, window_start, now, &mut planned);

    let triggers = core
        .transport
        .engine
        .update(&core.project, &core.transport.live_skips, delta);
    for trigger in &triggers {
        let at = window_start + Duration::from_secs_f64(trigger.offset_seconds);
        if at + LATE_TOLERANCE < now {
            core.late_notes_dropped += 1;
            continue;
        }
        push_step(&core.project, &core.transport, trigger, at, &mut planned);
    }

    core.scheduled_until = core.transport.engine.playing.then_some(window_end);
    planned
}

fn push_transport_outputs(
    transport: &mut Transport,
    window_start: Instant,
    now: Instant,
    planned: &mut Vec<PlannedMidi>,
) {
    for output in transport.take_outputs() {
        // Verspätete Clock-Pulse werden sofort nachgereicht, damit Folgegeräte
        // die Pulszahl behalten.
        let at = (window_start + Duration::from_secs_f64(output.offset_seconds())).max(now);
        planned.push(match output {
            TransportOutput::Panic { .. } => PlannedMidi::Panic { at },
            TransportOutput::Realtime { status, .. } => PlannedMidi::Message {
                at,
                data: [status, 0, 0],
                len: 1,
            },
        });
    }
}

/// Erzeugt Note-On/Off für einen Step: Mute, Solo, Live-Skips, Probability,
/// Ratchets, Gate und Songtransposition.
fn push_step(
    project: &Project,
    transport: &Transport,
    trigger: &StepTrigger,
    base_time: Instant,
    planned: &mut Vec<PlannedMidi>,
) {
    let any_solo = project.lanes.iter().any(|lane| lane.solo);
    let Some(lane) = project.lanes.get(trigger.lane) else {
        return;
    };
    if lane.muted || (any_solo && !lane.solo) {
        return;
    }
    if transport.live_skips.contains(&(trigger.lane, trigger.step)) {
        return;
    }
    let Some(step) = lane.steps.get(trigger.step) else {
        return;
    };
    if step.state != StepState::Active || step.notes.is_empty() {
        return;
    }
    if !probability_hits(
        PROBABILITY_SEED,
        trigger.lane,
        trigger.step,
        trigger.cycle,
        step.probability,
    ) {
        return;
    }
    let Some(chain) = project.chains.get(trigger.chain) else {
        return;
    };
    let channel = chain.route.channel.clamp(1, 16);
    let step_seconds = division_seconds(project.bpm, chain.division);
    let ratchets = step.ratchets.clamp(1, 8);
    let slice_seconds = step_seconds / f64::from(ratchets);
    for ratchet in 0..ratchets {
        let note_time = base_time + Duration::from_secs_f64(slice_seconds * f64::from(ratchet));
        for note in &step.notes {
            let pitch = if transport.song_playback_active && lane.kind == LaneKind::Melody {
                (i16::from(note.pitch) + i16::from(transport.song_transpose)).clamp(0, 127) as u8
            } else {
                note.pitch
            };
            let gate_seconds = (slice_seconds * f64::from(note.gate.clamp(0.05, 1.0)))
                .clamp(0.001, slice_seconds * 0.98);
            planned.push(PlannedMidi::Message {
                at: note_time,
                data: note_on(channel, pitch, note.velocity),
                len: 3,
            });
            planned.push(PlannedMidi::Message {
                at: note_time + Duration::from_secs_f64(gate_seconds),
                data: note_off(channel, pitch),
                len: 3,
            });
        }
    }
}

fn send(midi: &MidiSender, planned: Vec<PlannedMidi>) {
    for item in planned {
        match item {
            PlannedMidi::Message { at, data, len } => midi.schedule_short(at, data, len),
            PlannedMidi::Panic { at } => midi.schedule_panic(at),
        }
    }
}

/// Der laufende Sequencer-Thread. Beim Fallenlassen wird er sauber beendet.
pub struct SequencerThread {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl SequencerThread {
    pub fn spawn(core: SharedCore, midi: MidiSender) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = Arc::clone(&stop);
        let handle = thread::Builder::new()
            .name("klaus-sequencer".to_owned())
            .spawn(move || {
                while !thread_stop.load(Ordering::Relaxed) {
                    {
                        let mut core = lock(&core);
                        let planned = plan(&mut core, Instant::now());
                        // Unter der Sperre senden: So kann ein Stop aus der
                        // Oberfläche nie zwischen Planung und Versand rutschen.
                        send(&midi, planned);
                    }
                    thread::sleep(TICK);
                }
            })
            .expect("Sequencer-Thread muss gestartet werden können");
        Self {
            stop,
            handle: Some(handle),
        }
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for SequencerThread {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{LATE_TOLERANCE, PlannedMidi, SequencerCore, plan};
    use crate::model::{Direction, MidiClockMode, Project, SongClipSource, Step, StepDivision};
    use crate::transport::Transport;

    /// 120 BPM, nur Reihe 1 spielt durchgehend Sechzehntel (125 ms).
    fn core(clock: MidiClockMode) -> SequencerCore {
        let mut project = Project::demo();
        project.bpm = 120.0;
        project.midi_clock_mode = clock;
        project.song_clips.clear();
        for lane in &mut project.lanes {
            lane.steps = vec![Step::rest(); 16];
            lane.muted = false;
            lane.solo = false;
        }
        project.lanes[0].steps = vec![Step::active_with_pitch(60); 16];
        let chain = &mut project.chains[0];
        chain.division = StepDivision::Sixteenth;
        chain.swing = 0.5;
        chain.direction = Direction::Forward;
        SequencerCore::new(project, Transport::default())
    }

    fn start(core: &mut SequencerCore) {
        core.transport.toggle_transport(&mut core.project);
        core.transport.take_outputs();
    }

    /// Ruft `plan` wie ein unruhiger Thread mit wechselnden Abständen auf.
    fn run(core: &mut SequencerCore, t0: Instant, seconds: f64) -> Vec<PlannedMidi> {
        let jitter = [0.001, 0.0071, 0.0003, 0.0032, 0.0124, 0.0009, 0.0018];
        let mut elapsed = 0.0;
        let mut planned = Vec::new();
        let mut index = 0;
        while elapsed < seconds {
            planned.extend(plan(core, t0 + Duration::from_secs_f64(elapsed)));
            elapsed += jitter[index % jitter.len()];
            index += 1;
        }
        planned
    }

    fn seconds_since(t0: Instant, at: Instant) -> f64 {
        at.duration_since(t0).as_secs_f64()
    }

    fn note_ons(planned: &[PlannedMidi], t0: Instant) -> Vec<f64> {
        planned
            .iter()
            .filter_map(|item| match item {
                PlannedMidi::Message { at, data, .. } if data[0] & 0xF0 == 0x90 => {
                    Some(seconds_since(t0, *at))
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn notes_land_exactly_on_the_grid_despite_irregular_ticks() {
        let mut core = core(MidiClockMode::Internal);
        start(&mut core);
        let t0 = Instant::now();
        let notes = note_ons(&run(&mut core, t0, 2.0), t0);

        assert!(notes.len() >= 16, "nur {} Noten", notes.len());
        for (index, time) in notes.iter().enumerate() {
            let expected = 0.125 * index as f64;
            assert!(
                (time - expected).abs() < 1e-6,
                "Note {index} bei {time:.6} s statt {expected:.6} s"
            );
        }
        assert_eq!(core.late_notes_dropped, 0);
    }

    #[test]
    fn notes_are_planned_ahead_but_never_beyond_the_lookahead() {
        let mut core = core(MidiClockMode::Internal);
        start(&mut core);
        let t0 = Instant::now();
        let mut elapsed = 0.0;
        while elapsed < 1.0 {
            let now = t0 + Duration::from_secs_f64(elapsed);
            for item in plan(&mut core, now) {
                if let PlannedMidi::Message { at, data, .. } = item
                    && data[0] & 0xF0 == 0x90
                {
                    assert!(at >= now, "Note liegt in der Vergangenheit");
                    assert!(at <= now + super::LOOKAHEAD, "Note zu weit voraus");
                }
            }
            elapsed += 0.001;
        }
    }

    #[test]
    fn master_clock_pulses_are_evenly_spaced() {
        let mut core = core(MidiClockMode::Master);
        start(&mut core);
        let t0 = Instant::now();
        let pulses: Vec<f64> = run(&mut core, t0, 1.0)
            .iter()
            .filter_map(|item| match item {
                PlannedMidi::Message { at, data, len: 1 } if data[0] == 0xF8 => {
                    Some(seconds_since(t0, *at))
                }
                _ => None,
            })
            .collect();

        assert!(pulses.len() >= 48, "nur {} Pulse", pulses.len());
        for (index, time) in pulses.iter().enumerate() {
            let expected = (index + 1) as f64 / 48.0;
            assert!(
                (time - expected).abs() < 1e-6,
                "Puls {index} bei {time:.6} s statt {expected:.6} s"
            );
        }
    }

    #[test]
    fn a_stall_drops_late_notes_but_keeps_the_grid() {
        let mut core = core(MidiClockMode::Internal);
        start(&mut core);
        let t0 = Instant::now();
        let _ = plan(&mut core, t0);
        // Die Oberfläche blockiert eine halbe Sekunde, etwa durch einen Dialog.
        let resume = t0 + Duration::from_millis(500);
        let after = plan(&mut core, resume);

        assert!(core.late_notes_dropped >= 2);
        for time in note_ons(&after, t0) {
            assert!(t0 + Duration::from_secs_f64(time) + LATE_TOLERANCE >= resume);
            let steps = time / 0.125;
            assert!((steps - steps.round()).abs() < 1e-6, "Note bei {time} s");
        }
    }

    #[test]
    fn stopping_ends_the_plan_and_a_restart_begins_now() {
        let mut core = core(MidiClockMode::Internal);
        start(&mut core);
        let t0 = Instant::now();
        let _ = run(&mut core, t0, 0.3);

        core.transport.stop_transport(&mut core.project);
        core.transport.take_outputs();
        let stopped = t0 + Duration::from_millis(400);
        assert!(plan(&mut core, stopped).is_empty());

        start(&mut core);
        let restart = t0 + Duration::from_millis(700);
        let first = note_ons(&plan(&mut core, restart), t0);
        assert!((first[0] - 0.7).abs() < 1e-9, "Neustart bei {} s", first[0]);
    }

    #[test]
    fn stop_and_start_in_one_frame_begins_at_once() {
        let mut core = core(MidiClockMode::Internal);
        start(&mut core);
        let t0 = Instant::now();
        let _ = run(&mut core, t0, 0.3);

        // Ohne dass der Thread dazwischenkommt: Stop und sofortiger Neustart.
        core.transport.stop_transport(&mut core.project);
        start(&mut core);
        let restart = t0 + Duration::from_millis(310);
        let first = note_ons(&plan(&mut core, restart), t0);
        assert!(
            (first[0] - 0.31).abs() < 1e-9,
            "Neustart bei {} s",
            first[0]
        );
    }

    #[test]
    fn song_clip_change_panics_exactly_on_the_bar_line() {
        let mut core = core(MidiClockMode::Internal);
        let scene_id = core.project.scenes[0].id;
        for _ in 0..2 {
            let clip = core
                .project
                .add_song_clip(SongClipSource::Scene { scene_id });
            core.project.song_clips[clip].bars = 1;
            core.project.song_clips[clip].repeats = 1;
        }
        core.transport.start_song_playback(&mut core.project);
        core.transport.take_outputs();
        let t0 = Instant::now();
        let planned = run(&mut core, t0, 2.2);

        let panics: Vec<f64> = planned
            .iter()
            .filter_map(|item| match item {
                PlannedMidi::Panic { at } => Some(seconds_since(t0, *at)),
                PlannedMidi::Message { .. } => None,
            })
            .collect();
        assert_eq!(panics.len(), 1);
        assert!((panics[0] - 2.0).abs() < 1e-6, "Panic bei {} s", panics[0]);
    }

    #[test]
    fn follower_plays_immediately_and_reports_musical_time() {
        let mut core = core(MidiClockMode::Follower);
        start(&mut core);
        let now = Instant::now();
        core.transport.external_clock_pulses = 6;
        let planned = plan(&mut core, now);
        assert!((core.follower_seconds - 0.125).abs() < 1e-9);
        let notes = note_ons(&planned, now);
        assert!(!notes.is_empty());
        assert!(notes.iter().all(|time| *time == 0.0));
    }

    #[test]
    fn thread_advances_in_real_time_and_stops_cleanly() {
        let core = std::sync::Arc::new(std::sync::Mutex::new(core(MidiClockMode::Internal)));
        {
            let mut shared = super::lock(&core);
            let shared = &mut *shared;
            shared.transport.toggle_transport(&mut shared.project);
        }
        let midi = crate::midi::MidiService::new();
        let started = Instant::now();
        let mut thread = super::SequencerThread::spawn(std::sync::Arc::clone(&core), midi.sender());
        std::thread::sleep(Duration::from_millis(200));
        thread.stop();
        let elapsed = started.elapsed() + super::LOOKAHEAD;

        // Höchstens so viele Pulse, wie in die gelaufene Zeit plus Vorausplanung passen.
        let pulses = super::lock(&core).transport.pulses;
        let ceiling = (elapsed.as_secs_f64() * 48.0).ceil() as u64;
        assert!(pulses >= 2, "Thread ist nicht gelaufen");
        assert!(pulses <= ceiling, "{pulses} Pulse, erlaubt sind {ceiling}");
        let after_stop = super::lock(&core).transport.pulses;
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(super::lock(&core).transport.pulses, after_stop);
    }

    #[test]
    fn muted_lanes_stay_silent() {
        let mut core = core(MidiClockMode::Internal);
        core.project.lanes[0].muted = true;
        start(&mut core);
        let t0 = Instant::now();
        assert!(note_ons(&run(&mut core, t0, 0.5), t0).is_empty());
    }
}
