//! Only the launcher selects local executables and cloud credentials.
//! Network synthesis requires explicit consent on each cache miss.
mod doubao;
use crate::{media, ServerState};
use anyhow::{ensure, Context, Result};
use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{collections::BTreeMap, fs, path::PathBuf, process::Stdio, sync::Mutex, time::Duration};
use tokio::io::AsyncWriteExt;
use uuid::Uuid;

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub(super) enum Engine {
    Kokoro,
    Qwen,
    Qwen17,
    Doubao,
}

const SPEAKERS: [&str; 9] = [
    "vivian", "serena", "uncle_fu", "dylan", "eric", "ryan", "aiden", "ono_anna", "sohee",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub(super) struct Utterance {
    engine: Engine,
    voice: String,
    pub(super) text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    style: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    seed: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    speed: Option<f64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    polish: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Line {
    character: String,
    /// Mandarin text, up to 56 characters on one line.
    text: String,
    /// Optional gesture: wave, jump, blink or surprise.
    gesture: Option<String>,
    /// Acting direction for qwen17 or doubao, up to 100 printable characters.
    style: Option<String>,
    /// Qwen sampling seed, default 42. Change to try another take.
    seed: Option<u32>,
    /// Qwen sampling temperature 0.5–1.0, default 0.9.
    temperature: Option<f64>,
    /// Kokoro or Doubao speaking rate 0.8–1.2, default 1.0.
    speed: Option<f64>,
    /// Local models only. Shorten excess edge silence and balance speech levels.
    polish: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Dialogue {
    engine: Engine,
    /// Only with user consent. Allow sending uncached lines and style to
    /// Doubao for potentially billable synthesis. Default false (cache only).
    #[serde(default)]
    allow_cloud: bool,
    /// Optional per-line cast overrides. Other actors use project defaults for this engine.
    #[serde(default)]
    voices: BTreeMap<String, String>,
    lines: Vec<Line>,
    /// Treat the lines as alternate readings of the same text. Return takes only, without a timeline.
    #[serde(default)]
    alternatives: bool,
    /// Silence between lines, default 0.25s, up to 3s.
    gap: Option<f64>,
    /// Lead-in, default 0.25s, up to 3s.
    lead: Option<f64>,
    /// Animation frame rate, default 24, 12–30.
    fps: Option<u32>,
}

type Voices = BTreeMap<String, String>;
pub(super) type Cast = BTreeMap<Engine, Voices>;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct SetVoices {
    engine: Engine,
    /// Replace this engine's saved character IDs and voices. Empty clears them.
    /// Kokoro Mandarin "3"–"102", qwen or qwen17 e.g. "vivian" or "serena".
    /// For doubao use a seed-tts-2.0 speaker ID from get_media.speech or the console.
    voices: Voices,
}

impl SetVoices {
    pub(super) fn apply(self, state: &mut ServerState) -> Result<Value> {
        self.engine.check(&self.voices)?;
        let cast = &mut state.project_mut()?.cast;
        let previous = cast.clone();
        if self.voices.is_empty() {
            cast.remove(&self.engine);
        } else {
            cast.insert(self.engine, self.voices);
        }
        if let Err(e) = state.save_current_project() {
            state.project_mut()?.cast = previous;
            return Err(e);
        }
        Ok(json!({"cast":state.project()?.cast}))
    }
}

impl Engine {
    pub(super) fn check(self, voices: &Voices) -> Result<()> {
        ensure!(voices.len() <= 16, "up to 16 saved voices per engine");
        for (actor, voice) in voices {
            ensure!(
                !actor.trim().is_empty()
                    && actor.len() <= 64
                    && !actor.chars().any(char::is_control),
                "invalid character ID"
            );
            ensure!(
                match self {
                    Engine::Kokoro =>
                        voice.len() <= 3
                            && voice
                                .parse::<u8>()
                                .is_ok_and(|n| (3..=102).contains(&n) && n.to_string() == *voice),
                    Engine::Qwen | Engine::Qwen17 => SPEAKERS.contains(&voice.as_str()),
                    Engine::Doubao => doubao::valid_voice(voice),
                },
                "unknown voice for {actor}, see get_media.speech"
            );
        }
        Ok(())
    }
}

impl Dialogue {
    fn validate(&self) -> Result<Vec<Utterance>> {
        ensure!((1..=4).contains(&self.lines.len()), "use 1–4 lines");
        if self.alternatives {
            let first = &self.lines[0];
            ensure!(
                self.lines.iter().all(|l| l.character == first.character
                    && l.text.trim() == first.text.trim()
                    && l.gesture.is_none())
                    && self.gap.is_none()
                    && self.lead.is_none()
                    && self.fps.is_none(),
                "alternate takes require one actor and identical text without gestures or timing"
            );
        }
        ensure!(
            (12..=30).contains(&self.fps.unwrap_or(24))
                && [self.gap, self.lead]
                    .into_iter()
                    .flatten()
                    .all(|v| (0.0..=3.).contains(&v)),
            "use 12–30 fps and 0–3s gaps"
        );
        self.engine.check(&self.voices)?;
        self.lines
            .iter()
            .map(|l| {
                let text = l.text.trim();
                ensure!(
                    !text.is_empty()
                        && text.chars().count() <= 56
                        && !text.chars().any(char::is_control),
                    "each line needs 1–56 printable characters"
                );
                ensure!(
                    matches!(
                        l.gesture.as_deref(),
                        None | Some("wave" | "jump" | "blink" | "surprise")
                    ),
                    "unknown gesture"
                );
                let voice = self
                    .voices
                    .get(&l.character)
                    .context("missing character voice")?;
                let style = l.style.as_deref().map(str::trim).filter(|s| !s.is_empty());
                ensure!(
                    style.is_none_or(|s| matches!(self.engine, Engine::Qwen17 | Engine::Doubao)
                        && s.chars().count() <= 100
                        && !s.chars().any(char::is_control)),
                    "style requires qwen17 or doubao and up to 100 printable characters"
                );
                ensure!(
                    l.speed
                        .is_none_or(|v| matches!(self.engine, Engine::Kokoro | Engine::Doubao)
                            && (0.8..=1.2).contains(&v)),
                    "speed requires Kokoro or Doubao, use 0.8–1.2"
                );
                ensure!(
                    (matches!(self.engine, Engine::Qwen | Engine::Qwen17)
                        || (l.seed.is_none() && l.temperature.is_none()))
                        && l.temperature.is_none_or(|v| (0.5..=1.).contains(&v)),
                    "seed and temperature are Qwen-only, use temperature 0.5–1.0"
                );
                ensure!(
                    self.engine != Engine::Doubao || !l.polish.unwrap_or(false),
                    "polish is for local voices only"
                );
                Ok(Utterance {
                    engine: self.engine,
                    voice: voice.clone(),
                    text: text.into(),
                    style: style.map(str::to_owned),
                    seed: l.seed.filter(|s| *s != 42),
                    temperature: l.temperature.filter(|t| *t != 0.9),
                    speed: l
                        .speed
                        .map(|v| {
                            if self.engine == Engine::Doubao {
                                (v * 100.).round() / 100.
                            } else {
                                v
                            }
                        })
                        .filter(|s| *s != 1.),
                    polish: l.polish.unwrap_or(false),
                })
            })
            .collect()
    }
}

fn home() -> Option<PathBuf> {
    match std::env::var_os("STORYSEED_VOICE_HOME") {
        Some(path) => Some(PathBuf::from(path)),
        None => std::env::home_dir().map(|p| p.join(".storyseed/voices")),
    }
    .filter(|p| p.is_absolute())
}

fn interpreter() -> Option<PathBuf> {
    match std::env::var_os("STORYSEED_TTS_PYTHON") {
        Some(path) => Some(PathBuf::from(path)),
        None => home().map(|p| {
            p.join(if cfg!(windows) {
                "env/Scripts/python.exe"
            } else {
                "env/bin/python"
            })
        }),
    }
    .filter(|p| p.is_absolute() && p.is_file())
}

pub(super) fn cli() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(2).collect();
    match args.as_slice() {
        [cmd] if cmd == "status" => {
            println!(
                "{}",
                serde_json::to_string_pretty(
                    &json!({"home":home(),"python":interpreter(),"speech":status()})
                )?
            );
        }
        [cmd, engine]
            if cmd == "install" && matches!(engine.as_str(), "kokoro" | "qwen" | "qwen17") =>
        {
            let dir = home().context("set STORYSEED_VOICE_HOME to an absolute directory")?;
            let python = std::env::var_os("STORYSEED_SETUP_PYTHON").unwrap_or_else(|| {
                if cfg!(windows) {
                    "python".into()
                } else {
                    "python3".into()
                }
            });
            let result = std::process::Command::new(python)
                .args([
                    "-I",
                    "-X",
                    "utf8",
                    "-c",
                    include_str!("../../../scripts/prepare-speech.py"),
                    engine,
                    "--home",
                ])
                .arg(&dir)
                .status()
                .context("install Python 3.12 with pip or set STORYSEED_SETUP_PYTHON")?;
            ensure!(
                result.success(),
                "voice setup failed, check Python 3.12, pip and network, then retry"
            );
            ensure!(
                status()[engine]["configured"] == true,
                "check STORYSEED_TTS_PYTHON and STORYSEED_VOICE_HOME overrides"
            );
            println!("Ready: {engine}. Refresh Studio to check the voice status.");
        }
        _ => anyhow::bail!(
            "usage: storyseed voices status | storyseed voices install kokoro|qwen|qwen17"
        ),
    }
    Ok(())
}
pub(super) fn status() -> Value {
    let root = home();
    let py = interpreter().is_some();
    let files = |dir: &str, names: &[&str]| {
        py && root
            .as_ref()
            .is_some_and(|p| names.iter().all(|name| p.join(dir).join(name).is_file()))
    };
    let kokoro = files(
        "kokoro-int8-multi-lang-v1_1",
        &[
            "model.int8.onnx",
            "voices.bin",
            "tokens.txt",
            "lexicon-zh.txt",
            "lexicon-us-en.txt",
            "phone-zh.fst",
            "date-zh.fst",
            "number-zh.fst",
        ],
    );
    let qwen = |folder| {
        files(
            folder,
            &[
                "model.safetensors",
                "speech_tokenizer/model.safetensors",
                "config.json",
                "speech_tokenizer/config.json",
                "vocab.json",
                "merges.txt",
                "tokenizer_config.json",
                "preprocessor_config.json",
            ],
        )
    };
    json!({"kokoro":{"configured":kokoro,"voices":"3–57 female, 58–102 male"},
      "qwen":{"configured":qwen("qwen"),"voices":SPEAKERS},
      "qwen17":{"configured":qwen("qwen17"),"voices":SPEAKERS},
      "doubao":doubao::status()})
}

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        for i in 0..4 {
            let _ = fs::remove_file(self.0.join(format!("{i}.wav")));
        }
        let _ = fs::remove_file(self.0.join("report.json"));
        let _ = fs::remove_dir(&self.0);
    }
}

// Only accept the worker's canonical mono PCM16 WAV layout.
pub(super) fn duration(bytes: &[u8]) -> Result<f64> {
    ensure!(
        (44..=2_880_044).contains(&bytes.len())
            && &bytes[..4] == b"RIFF"
            && &bytes[8..16] == b"WAVEfmt "
            && bytes[20..24] == [1, 0, 1, 0]
            && bytes[34..36] == [16, 0]
            && &bytes[36..40] == b"data",
        "invalid voice WAV"
    );
    let u32_at = |n| u32::from_le_bytes(bytes[n..n + 4].try_into().unwrap());
    let rate = u32_at(24);
    ensure!(
        (8000..=48000).contains(&rate)
            && u32_at(4) as usize == bytes.len() - 8
            && u32_at(16) == 16
            && u32_at(28) == rate * 2
            && bytes[32..34] == [2, 0]
            && u32_at(40) as usize == bytes.len() - 44
            && bytes.len() & 1 == 0,
        "bad voice sample count"
    );
    let seconds = (bytes.len() - 44) as f64 / (2. * rate as f64);
    ensure!(
        (0.1..30.).contains(&seconds),
        "speech length outside limits"
    );
    Ok(seconds)
}

async fn run_local(engine: Engine, lines: &[Utterance]) -> Result<(Vec<Vec<u8>>, Value)> {
    let python = interpreter().context("use storyseed voices install kokoro, qwen or qwen17")?;
    let home = home()
        .filter(|p| p.is_dir())
        .context("configure STORYSEED_VOICE_HOME with the local model folder")?;
    let path = std::env::temp_dir().join(format!("storyseed-voice-{}", Uuid::new_v4()));
    fs::create_dir(&path)?;
    let dir = Scratch(path);
    let mut cmd = tokio::process::Command::new(python);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    let mut child = cmd
        .args(["-I", "-X", "utf8", "-c", include_str!("speech.py")])
        .env_remove(doubao::KEY)
        .env("STORYSEED_VOICE_HOME", &home)
        .env("HF_HOME", home.join("hf_cache"))
        .current_dir(&dir.0)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    let payload = serde_json::to_vec(&json!({"engine":engine,"lines":lines}))?;
    let mut stdin = child.stdin.take().context("missing voice pipe")?;
    stdin.write_all(&payload).await?;
    drop(stdin);
    let result = tokio::time::timeout(Duration::from_secs(900), child.wait_with_output())
        .await
        .context("local speech timed out")??;
    if !result.status.success() {
        let error = String::from_utf8_lossy(&result.stderr);
        anyhow::bail!(
            "local speech failed: {}",
            error
                .lines()
                .last()
                .unwrap_or("check the voice environment")
                .chars()
                .take(280)
                .collect::<String>()
        );
    }
    let report = serde_json::from_slice(&fs::read(dir.0.join("report.json"))?)?;
    let waves = (0..lines.len())
        .map(|i| fs::read(dir.0.join(format!("{i}.wav"))))
        .collect::<std::io::Result<Vec<_>>>()?;
    Ok((waves, report))
}

// A very short onset followed by a long gap can indicate a lost word.
// A deliberate hesitation can look identical. Flag it, never cut the audio.
// Called only after duration() has checked the PCM header and length.
fn opening_gap_ms(wav: &[u8]) -> Option<usize> {
    let rate = u32::from_le_bytes(wav[24..28].try_into().unwrap()) as usize;
    let blocks: Vec<f64> = wav[44..]
        .chunks_exact(2 * ((rate + 50) / 100))
        .map(|b| {
            let sum: f64 = b
                .chunks_exact(2)
                .map(|pair| {
                    let v = f64::from(i16::from_le_bytes([pair[0], pair[1]]));
                    v * v
                })
                .sum();
            sum / (b.len() / 2) as f64
        })
        .collect();
    let peak = blocks.iter().copied().fold(0.0_f64, f64::max);
    let threshold = (peak * 0.04_f64.powi(2)).max(32. * 32.);
    let mut active = blocks
        .iter()
        .enumerate()
        .filter_map(|(i, &power)| (power > threshold).then_some(i));
    let first = active.next()?;
    let mut previous = first;
    for i in active {
        let skipped = i - previous - 1;
        if skipped >= 50 {
            return Some(skipped * 10);
        }
        if i - first >= 12 {
            break;
        }
        previous = i;
    }
    None
}

fn cached(state: &ServerState, key: &Utterance) -> Option<(String, f64, Option<usize>)> {
    let p = state.project().ok()?;
    p.assets
        .values()
        .filter(|a| a.speech.as_ref() == Some(key))
        .find_map(|a| {
            let path = media::source(p, &a.asset_id).ok()?;
            if fs::metadata(&path).ok()?.len() > 2_880_044 {
                return None;
            }
            let wav = fs::read(path).ok()?;
            Some((
                a.asset_id.clone(),
                duration(&wav).ok()?,
                opening_gap_ms(&wav),
            ))
        })
}

static SLOT: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);
pub(super) async fn synthesize(
    lock: &Mutex<ServerState>,
    mut request: Dialogue,
    studio: Option<&str>,
) -> Result<Value> {
    let _slot = SLOT.try_acquire().context("speech is busy")?;
    let (session, keys, unique, order, mut clips) = {
        let state = lock.lock().unwrap();
        let project = state.project()?;
        crate::studio::check(project, studio)?;
        ensure!(
            request.lines.len() <= 4 && request.voices.len() <= 4,
            "up to four lines and voice overrides"
        );
        if let Some(defaults) = project.cast.get(&request.engine) {
            for line in &request.lines {
                if let Some(voice) = defaults.get(&line.character) {
                    request
                        .voices
                        .entry(line.character.clone())
                        .or_insert_with(|| voice.clone());
                }
            }
        }
        let keys = request.validate()?;
        let mut unique = vec![];
        let mut order = vec![];
        for key in &keys {
            order.push(unique.iter().position(|k| k == key).unwrap_or_else(|| {
                unique.push(key.clone());
                unique.len() - 1
            }));
        }
        let session = project.session_id;
        let clips = unique.iter().map(|k| cached(&state, k)).collect::<Vec<_>>();
        (session, keys, unique, order, clips)
    };
    let (indices, missing): (Vec<_>, Vec<_>) = unique
        .iter()
        .zip(&clips)
        .enumerate()
        .filter(|(_, (_, clip))| clip.is_none())
        .map(|(i, (k, _))| (i, k.clone()))
        .unzip();
    let (waves, report) = if missing.is_empty() {
        (vec![], Value::Null)
    } else if request.engine == Engine::Doubao {
        ensure!(request.allow_cloud, "Doubao requires user consent and allow_cloud=true to send {} uncached line(s) for potentially paid synthesis", missing.len());
        doubao::run(&missing).await?
    } else {
        run_local(request.engine, &missing).await?
    };
    let mut seconds: Vec<_> = clips
        .iter()
        .map(|clip| clip.as_ref().map_or(0., |c| c.1))
        .collect();
    for (&i, wav) in indices.iter().zip(&waves) {
        seconds[i] = duration(wav)?;
    }
    let total = request.lead.unwrap_or(0.25)
        + request.gap.unwrap_or(0.25) * (keys.len() - 1) as f64
        + order.iter().map(|&i| seconds[i]).sum::<f64>();
    ensure!(
        request.alternatives || total <= 30.,
        "dialogue exceeds 30 seconds, split it across shots"
    );
    let mut state = lock.lock().unwrap();
    crate::studio::check(state.project()?, studio)?;
    ensure!(
        state.project()?.session_id == session,
        "project changed during speech synthesis"
    );
    let mut added = vec![];
    let result = (|| -> Result<()> {
        for (&index, wav) in indices.iter().zip(&waves) {
            let key = &unique[index];
            let name = format!("voice-{}.wav", key.voice);
            let record = state.stage_asset(
                name,
                Some("audio/wav".into()),
                wav.as_slice(),
                Some(key.clone()),
            )?;
            clips[index] = Some((record.asset_id.clone(), seconds[index], opening_gap_ms(wav)));
            added.push(record);
        }
        if !added.is_empty() {
            state.save_current_project()?;
        }
        Ok(())
    })();
    if let Err(err) = result {
        for record in added.iter().rev() {
            state.rollback_asset(record)
        }
        return Err(err);
    }
    if request.alternatives {
        let takes: Vec<_> = order
            .iter()
            .map(|&index| {
                let (source, seconds, gap) = clips[index].as_ref().unwrap();
                json!({"source":source,"seconds":seconds,"speech":unique[index],"opening_gap_ms":gap})
            })
            .collect();
        return Ok(json!({"engine":request.engine, "created":added.len(),
            "reused":keys.len()-added.len(), "timing":report, "takes":takes}));
    }
    let mut tracks = vec![];
    let mut captions = vec![];
    let mut cues = vec![];
    let mut dialogue = vec![];
    let mut start = request.lead.unwrap_or(0.25);
    let fps = request.fps.unwrap_or(24);
    let frames = ((total + 0.25).min(30.) * fps as f64).ceil() as u32;
    for (line, index) in request.lines.iter().zip(order) {
        let key = &unique[index];
        let (source, length, gap) = clips[index].as_ref().unwrap();
        let end = start + length;
        let first = (start * fps as f64).round() as u32;
        let last = (end * fps as f64).round() as u32;
        let action = match line.gesture.as_deref() {
            Some("wave") if last - first >= 20 => {
                json!({"kind":"wave","start":first,"end":last,"cycles":((last-first-12)/8).min(3)})
            }
            Some("jump") if last - first >= 12 => json!({"kind":"jump","start":first,"end":last}),
            Some("surprise") => json!({"kind":"surprise","start":first,"end":last}),
            Some(_) => json!({"kind":"blink","start":first,"end":last.min(first+3)}),
            None => Value::Null,
        };
        let mut cue = json!({"character":line.character,"voice":key.voice,"source":source,"seconds":length,"action":action});
        if let Some(ms) = gap {
            cue["opening_gap_ms"] = json!(ms);
        }
        cues.push(cue);
        tracks.push(json!({"source":source,"delay":start}));
        dialogue.push(json!({"character":line.character,"source":source,"delay":start}));
        captions.push(json!({"start":start,"end":end,"text":key.text}));
        start = end + request.gap.unwrap_or(0.25);
    }
    Ok(
        json!({"engine":request.engine,"created":added.len(),"reused":keys.len()-added.len(),"timing":report,
        "fps":fps,"frames":frames,"cues":cues,"dialogue":dialogue,"tracks":tracks,"captions":captions}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alternative_readings_keep_the_same_script() {
        let mut d: Dialogue = serde_json::from_value(json!({
            "engine":"qwen17","voices":{"a":"vivian","b":"serena"},"alternatives":true,
            "lines":[{"character":"a","text":"你好。"},{"character":"a","text":"你好。","seed":43}]
        }))
        .unwrap();
        let keys = d.validate().unwrap();
        assert_ne!(keys[0], keys[1]);
        d.lines[1].character = "b".into();
        assert!(d.validate().is_err());
        d.lines[1].character = "a".into();
        d.gap = Some(0.);
        assert!(d.validate().is_err());
        d.gap = None;
        d.lines[1].text = "再见。".into();
        assert!(d.validate().is_err());
        d.lines.clear();
        assert!(d.validate().is_err());
    }

    #[test]
    fn voice_ids_are_canonical_and_engine_specific() {
        let mut d: Dialogue = serde_json::from_value(json!({
            "engine":"kokoro", "voices":{"a":"3"},
            "lines":[{"character":"a","text":"  下雨了！ "}]
        }))
        .unwrap();
        assert_eq!(d.validate().unwrap()[0].text, "下雨了！");
        for id in ["03", "+3", "2", "103", "vivian", "../3"] {
            d.voices.insert("a".into(), id.into());
            assert!(d.validate().is_err());
        }
        d.engine = Engine::Qwen;
        d.voices.insert("a".into(), "vivian".into());
        assert!(d.validate().is_ok());
        d.lines[0].text = "雨".repeat(57);
        assert!(d.validate().is_err());
    }

    #[test]
    fn take_settings_distinguish_cache_entries_and_preserve_legacy_recordings() {
        let mut d: Dialogue = serde_json::from_value(json!({
            "engine":"qwen", "voices":{"a":"serena"},
            "lines":[{"character":"a","text":"下雨了！","seed":42,"temperature":0.9}]
        }))
        .unwrap();
        let old = json!({"engine":"qwen","voice":"serena","text":"下雨了！"});
        assert_eq!(
            serde_json::to_value(&d.validate().unwrap()[0]).unwrap(),
            old
        );
        d.lines[0].style = Some(" 轻快 ".into());
        assert!(d.validate().is_err());
        d.engine = Engine::Qwen17;
        let first = d.validate().unwrap();
        assert_eq!(first[0].style.as_deref(), Some("轻快"));
        d.lines[0].seed = Some(123);
        let second = d.validate().unwrap();
        assert_ne!(first, second);
        d.lines[0].polish = Some(true);
        assert_ne!(second, d.validate().unwrap());
        d.lines[0].temperature = Some(1.5);
        assert!(d.validate().is_err());
        d.lines[0].temperature = None;
        d.lines[0].style = Some("风".repeat(101));
        assert!(d.validate().is_err());
        d.lines[0].style = None;
        d.lines[0].speed = Some(0.9);
        assert!(d.validate().is_err());
        d.engine = Engine::Kokoro;
        d.voices.insert("a".into(), "3".into());
        assert!(d.validate().is_err());
        d.lines[0].seed = None;
        assert_eq!(d.validate().unwrap()[0].speed, Some(0.9));
        d.lines[0].speed = Some(0.);
        assert!(d.validate().is_err());
    }

    #[test]
    fn warn_only_on_short_isolated_onsets() {
        for rate in [8000u32, 24000, 48000] {
            let unit = (rate / 100) as usize;
            let signal = |onset: usize, silence: usize| {
                let mut wav = vec![0; 44];
                wav[24..28].copy_from_slice(&rate.to_le_bytes());
                for (n, v) in [(9, 0i16), (onset, 5000), (silence, 3), (75, 24000)] {
                    wav.extend(v.to_le_bytes().repeat(n * unit));
                }
                opening_gap_ms(&wav)
            };
            assert_eq!(signal(11, 95), Some(950));
            assert_eq!(signal(12, 50), Some(500));
            assert_eq!(signal(12, 49), None);
            assert_eq!(signal(13, 96), None);
            assert_eq!(signal(0, 60), None);
        }
    }

    #[test]
    fn only_complete_pcm_samples_count_toward_dialogue_duration() {
        let mut wav = vec![0; 16044];
        wav[..4].copy_from_slice(b"RIFF");
        wav[8..16].copy_from_slice(b"WAVEfmt ");
        wav[36..40].copy_from_slice(b"data");
        for (offset, value) in [
            (4, 16036u32),
            (16, 16),
            (20, 65537),
            (24, 8000),
            (28, 16000),
            (32, 1048578),
            (40, 16000),
        ] {
            wav[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        assert_eq!(duration(&wav).unwrap(), 1.);
        assert!(duration(&wav[..42]).is_err());
        assert!(duration(&wav[..16043]).is_err());
        wav[22] = 2;
        assert!(duration(&wav).is_err());
    }
}
