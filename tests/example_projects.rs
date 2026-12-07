//! Beispielprojekte, die der Installer nach Dokumente\KLAUS Sequencer 58\Beispiele
//! kopiert. Sie entstehen aus Code, damit sie zum aktuellen Projektformat und
//! zu den aktuellen Generatoren passen.
//!
//! Ändert sich etwas, schlägt `example_projects_are_up_to_date` fehl. Dann neu
//! erzeugen mit: `cargo test --test example_projects -- --ignored`

use std::path::PathBuf;

use klaus_sequencer_58::model::{ChordProgression, MusicalScale, Project, SongClipSource};
use klaus_sequencer_58::scene_generator::{create_scene, generate_scene};

fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("installer/beispiele")
}

/// Fügt mit dem Szenengenerator eine Szene hinzu und setzt sie als Clip in
/// den Song.
fn generated_scene(project: &mut Project, seed: u64, energy: u8, name: &str, bars: u16) {
    project.generation_plan.seed = seed;
    project.generation_plan.scene_energy = energy;
    let keep = vec![false; project.lanes.len()];
    let lanes = generate_scene(project, &keep);
    let scene = create_scene(project, &lanes, name).expect("Szene");
    let scene_id = project.scenes[scene].id;
    let clip = project.add_song_clip(SongClipSource::Scene { scene_id });
    project.song_clips[clip].bars = bars;
    project.song_clips[clip].repeats = 1;
}

fn night_drive() -> Project {
    let mut project = Project::demo();
    let scene_id = project.scenes[0].id;
    let clip = project.add_song_clip(SongClipSource::Scene { scene_id });
    project.song_clips[clip].bars = 8;
    project.add_song_marker(0, "Fahrt");
    project
}

fn kosmische_kadenz() -> Project {
    let mut project = Project::blank();
    project.title = "Kosmische Kadenz".to_owned();
    project.bpm = 112.0;
    project.ensure_generation_plan();
    project.generation_plan.root = 2;
    project.generation_plan.scale = MusicalScale::Dorian;
    project.generation_plan.progression = ChordProgression::Cadence;
    generated_scene(&mut project, 58, 35, "Intro", 4);
    generated_scene(&mut project, 59, 70, "Thema", 8);
    generated_scene(&mut project, 60, 45, "Ausklang", 4);
    project.add_song_marker(0, "Intro");
    project.add_song_marker(4, "Thema");
    project.add_song_marker(12, "Ausklang");
    // Filter öffnet sich über das Thema und schließt im Ausklang.
    let chain_id = project.chains[2].id;
    let lane = project.add_automation_lane(chain_id, 74);
    for (bar, value) in [(0, 40), (4, 60), (12, 110), (16, 50)] {
        project.automation_lanes[lane].set_point(bar * 96, value);
    }
    project
}

fn pendel_in_a_moll() -> Project {
    let mut project = Project::blank();
    project.title = "Pendel in A-Moll".to_owned();
    project.bpm = 96.0;
    project.ensure_generation_plan();
    project.generation_plan.root = 9;
    project.generation_plan.scale = MusicalScale::NaturalMinor;
    project.generation_plan.progression = ChordProgression::Pendulum;
    generated_scene(&mut project, 1958, 30, "Ruhe", 8);
    generated_scene(&mut project, 1959, 55, "Bewegung", 8);
    project
}

fn examples() -> Vec<(&'static str, Project)> {
    vec![
        ("Night Drive.klaus58", night_drive()),
        ("Kosmische Kadenz.klaus58", kosmische_kadenz()),
        ("Pendel in A-Moll.klaus58", pendel_in_a_moll()),
    ]
}

#[test]
fn example_projects_are_up_to_date() {
    for (name, expected) in examples() {
        let path = folder().join(name);
        let json = std::fs::read_to_string(&path).unwrap_or_else(|_| {
            panic!("{name} fehlt; erzeugen mit cargo test --test example_projects -- --ignored")
        });
        let stored = Project::from_json(&json).expect("Beispiel lesbar");
        assert!(
            stored == expected,
            "{name} ist veraltet; neu erzeugen mit cargo test --test example_projects -- --ignored"
        );
        assert!(stored.validate_chains().is_ok());
        assert!(!stored.song_clips.is_empty(), "{name} hat einen Song");
    }
}

#[test]
#[ignore = "erzeugt die Beispielprojekte neu"]
fn write_example_projects() {
    std::fs::create_dir_all(folder()).unwrap();
    for (name, project) in examples() {
        std::fs::write(folder().join(name), project.to_json().unwrap()).unwrap();
    }
}
