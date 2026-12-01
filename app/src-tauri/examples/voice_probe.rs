//! A saved meeting through the live pipeline with the user's saved voice, as a recording would go:
//! who each sentence goes to (0 is "Tu"). For checking the speakers of a meeting that went wrong.
//!     cargo run --release --example voice_probe -- <meeting.ogg> [<app data dir>] [threshold] [room]
//! The data dir holds voice.json (macOS: ~/Library/Application Support/com.quicodomingo.murmur).
use std::path::PathBuf;

use transcriptor_lib::audio::Source;
use transcriptor_lib::engine::{Channel, Event, LiveModel, Models, SAMPLE_RATE, models_dir};
use transcriptor_lib::pipeline::Pipeline;
use transcriptor_lib::{playback, voice};

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let audio = PathBuf::from(&args[1]);
    let data = args.get(2).map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(std::env::var("HOME").unwrap()).join("Library/Application Support/com.quicodomingo.murmur")
    });
    let threshold: f32 = args.get(3).and_then(|t| t.parse().ok()).unwrap_or(0.7);
    let room = args.get(4).is_none_or(|r| r != "alone");
    let channels = playback::decode_channels(&audio)?;
    let (mic, system) = (channels.first().cloned().unwrap_or_default(), channels.get(1).cloned());
    let models = Models::load(&models_dir(), LiveModel::CatalanSpanish)?;
    let mut pipeline = Pipeline::new(&models, true, system.is_some(), 6, threshold, None, vec![])?;
    match voice::load(&data) {
        Some(v) => pipeline.known_speakers(Channel::Mic, vec![(0, v.embedding)], 1),
        None => println!("(no saved voice in {})", data.display()),
    }
    if system.is_some() {
        pipeline.mic_speakers(if room { 6 } else { 1 });
    }
    let mut events = vec![];
    let step = SAMPLE_RATE / 10;
    for start in (0..mic.len()).step_by(step) {
        let end = (start + step).min(mic.len());
        events.extend(pipeline.push(Source::Mic, &mic[start..end]));
        if let Some(sys) = &system {
            events.extend(pipeline.push(Source::System, &sys[start.min(sys.len())..end.min(sys.len())]));
        }
    }
    events.extend(pipeline.finish()?.0);
    for e in events {
        if let Event::Final { start, end, speaker, text, .. } = e {
            println!("{start:6.1}-{end:6.1}  speaker {speaker}{}  {text}", if speaker == 0 { " (Tu)" } else { "" });
        }
    }
    Ok(())
}
