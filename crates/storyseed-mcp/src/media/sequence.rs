//! An ordered set of intact animation renders, with derived dialogue positions.
//! The first N tracks and captions travel with their shots. Remaining audio
//! uses absolute time on the finished film.
use super::{captions, dub, Audio, Caption, Clip, Draft, Edit};
use crate::{motion::ExportArgs, studio, ProjectContext, ServerState};
use anyhow::{ensure, Context, Result};
use rmcp::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{path::PathBuf, sync::Mutex};
use uuid::Uuid;

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Shot {
    composition_id: String,
    /// Current animation token in get_media.canvases.
    animation: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Assemble {
    revision: u64,
    /// Distinct canvases in playback order. Each must have a timeline.
    shots: Vec<Shot>,
    /// Overlap in seconds, zero or 0.1 to 2. Leave enough space between lines.
    #[serde(default)]
    crossfade: f64,
    /// Intentionally discard an existing edit and its manual changes.
    #[serde(default)]
    replace: bool,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Arrange {
    revision: u64,
    /// All linked composition IDs, each exactly once, in the desired order.
    order: Vec<String>,
    /// Leave out to keep the existing transition.
    crossfade: Option<f64>,
    /// Optional unsaved version of the same edit, for interactive use.
    edit: Option<Edit>,
}

impl Arrange {
    pub(crate) fn preview(self, state: &ServerState) -> Result<Value> {
        let p = state.project()?;
        let saved = p.edit.as_ref().context("请先组合动画镜头")?;
        ensure!(saved.revision == self.revision, "剪辑已更新，请重新载入");
        let mut edit = self.edit.unwrap_or_else(|| saved.edit.clone());
        let n = edit.linked_lines(p)?;
        ensure!(
            n > 0 && self.order.len() == edit.clips.len(),
            "请列出全部关联镜头"
        );
        let mut groups = std::collections::HashMap::new();
        let mut start = 0;
        for clip in std::mem::take(&mut edit.clips) {
            let id = clip.shot.clone().context("missing shot")?;
            let end = start
                + p.compositions[&id]
                    .timeline
                    .as_ref()
                    .context("missing timeline")?
                    .dialogue
                    .len();
            groups.insert(id, (clip, start..end));
            start = end;
        }
        let mut tracks = std::mem::take(&mut edit.tracks);
        let captions = std::mem::take(&mut edit.captions);
        for id in self.order {
            let (clip, lines) = groups.remove(&id).context("镜头重复或不存在")?;
            edit.clips.push(clip);
            edit.tracks.extend_from_slice(&tracks[lines.clone()]);
            edit.captions.extend_from_slice(&captions[lines]);
        }
        edit.tracks.extend(tracks.drain(n..));
        if let Some(seconds) = self.crossfade {
            edit.crossfade = seconds;
        }
        edit.reflow(p)?;
        edit.inputs(p)?;
        Ok(json!({"edit":edit, "revision":self.revision}))
    }
}

struct Cue {
    asset: String,
    text: String,
    start: f64,
    end: f64,
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

impl Edit {
    fn cues(&self, p: &ProjectContext) -> Result<Vec<Cue>> {
        ensure!((1..=12).contains(&self.clips.len()), "use 1–12 shots");
        ensure!(
            self.crossfade == 0. || (self.clips.len() > 1 && (0.1..=2.).contains(&self.crossfade)),
            "invalid crossfade"
        );
        let mut cues = Vec::new();
        let mut seconds = 0.;
        let mut frames = 0u32;
        let mut last = 0.;
        for (index, c) in self.clips.iter().enumerate() {
            let id = c.shot.as_ref().context("不可混用关联镜头与普通片段")?;
            ensure!(
                !self.clips[..index]
                    .iter()
                    .any(|other| other.shot == c.shot || other.source == c.source),
                "镜头或片段重复"
            );
            let t = p
                .compositions
                .get(id)
                .and_then(|m| m.timeline.as_ref())
                .context("找不到关联镜头的动画")?;
            ensure!(
                c.start == 0.
                    && c.end.is_some_and(|end| close(end, t.seconds()))
                    && c.source.starts_with("exports/")
                    && c.source.ends_with(".mp4"),
                "关联镜头需要完整的动画 MP4"
            );
            // Match the exporter's cumulative 30 fps rounding, also at 23/24/29 fps.
            let offset = f64::from(frames - index as u32 * self.overlap()) / 30.;
            seconds += t.seconds();
            ensure!(seconds <= 300.001, "edit exceeds 300 seconds");
            let next = (seconds * 30.).round() as u32;
            self.check_length(index, next - frames)?;
            frames = next;
            for line in &t.dialogue {
                ensure!(cues.len() < 24, "最多 24 句对白");
                let (text, length) = dub::take(p, &line.source)?;
                let start = offset + line.delay;
                let end = start + length;
                ensure!(
                    start + 1e-6 >= last && line.delay + length <= t.seconds() + 1e-6,
                    "第 {} 个镜头对白重叠或越界，请缩短叠化或调整留白",
                    index + 1
                );
                cues.push(Cue {
                    asset: line.source.clone(),
                    text: text.into(),
                    start,
                    end,
                });
                last = end;
            }
        }
        ensure!(!cues.is_empty(), "需要至少一句对白");
        Ok(cues)
    }

    pub(super) fn linked_lines(&self, p: &ProjectContext) -> Result<usize> {
        if !self.clips.iter().any(|c| c.shot.is_some()) {
            return Ok(0);
        }
        let cues = self.cues(p)?;
        ensure!(
            self.audio.is_none()
                && self.tracks.len() >= cues.len()
                && self.captions.len() == cues.len(),
            "关联对白、字幕和录音数量不一致"
        );
        for (i, cue) in cues.iter().enumerate() {
            let a = &self.tracks[i];
            let c = &self.captions[i];
            ensure!(
                a.start == 0.
                    && a.source == cue.asset
                    && close(a.delay, cue.start)
                    && close(c.start, cue.start)
                    && close(c.end, cue.end),
                "第 {} 句与镜头不一致，未覆盖手动修改",
                i + 1
            );
        }
        Ok(cues.len())
    }

    // Called with the revised timeline temporarily installed, under the state lock.
    pub(super) fn reflow(&mut self, p: &ProjectContext) -> Result<()> {
        for clip in &mut self.clips {
            let id = clip.shot.as_ref().context("missing shot")?;
            clip.end = Some(
                p.compositions
                    .get(id)
                    .and_then(|m| m.timeline.as_ref())
                    .context("missing timeline")?
                    .seconds(),
            );
        }
        for (i, cue) in self.cues(p)?.iter().enumerate() {
            self.tracks.get_mut(i).context("missing audio")?.delay = cue.start;
            let c = self.captions.get_mut(i).context("missing caption")?;
            c.start = cue.start;
            c.end = cue.end;
        }
        Ok(())
    }
}

// Only paths created by this request are eligible for rollback. Keep the guard
// alive across each blocking render so cancellation also discards unused output.
#[derive(Default)]
pub(super) struct Pending(Vec<PathBuf>);
impl Pending {
    pub(super) async fn render(mut self, job: crate::motion::Job) -> Result<Self> {
        tokio::task::spawn_blocking(move || {
            let path = job.destination().to_owned();
            job.run()?;
            self.0.push(path);
            Ok(self)
        })
        .await?
    }

    pub(super) fn keep(mut self) {
        self.0.clear();
    }
}
impl Drop for Pending {
    fn drop(&mut self) {
        for path in &self.0 {
            let _ = std::fs::remove_file(path);
        }
    }
}

impl Assemble {
    fn check(&self, state: &ServerState, url: Option<&str>, session: Uuid) -> Result<()> {
        let p = state.project()?;
        studio::check(p, url)?;
        ensure!(
            p.session_id == session && p.edit.as_ref().map_or(0, |d| d.revision) == self.revision,
            "工程或剪辑已变更，请重新载入"
        );
        ensure!(
            p.edit.is_none() || self.replace,
            "已有剪辑，需显式指定 replace 才能重建"
        );
        for shot in &self.shots {
            let id = &shot.composition_id;
            let t = p
                .compositions
                .get(id)
                .and_then(|m| m.timeline.as_ref())
                .context("镜头不存在或没有动画")?;
            ensure!(
                dub::key(t, state.store.get(id)?.revision)? == shot.animation,
                "动画已变更，请重新载入"
            );
        }
        Ok(())
    }

    pub(crate) async fn apply(self, lock: &Mutex<ServerState>, url: Option<&str>) -> Result<Value> {
        static SLOT: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);
        let _permit = SLOT.try_acquire().context("已有剪辑正在组合")?;
        ensure!((1..=12).contains(&self.shots.len()), "use 1–12 shots");
        let (session, draft) = {
            let state = lock.lock().unwrap();
            let p = state.project()?;
            self.check(&state, url, p.session_id)?;
            let clips = self
                .shots
                .iter()
                .map(|s| Clip {
                    shot: Some(s.composition_id.clone()),
                    source: format!("exports/shot-{}.mp4", Uuid::new_v4()),
                    start: 0.,
                    end: p.compositions[&s.composition_id]
                        .timeline
                        .as_ref()
                        .map(|t| t.seconds()),
                })
                .collect();
            let mut edit = Edit {
                clips,
                audio: None,
                tracks: vec![],
                captions: vec![],
                crossfade: self.crossfade,
                original_volume: 1.,
                size: None,
            };
            for cue in edit.cues(p)? {
                edit.tracks.push(Audio {
                    source: cue.asset,
                    delay: cue.start,
                    start: 0.,
                    volume: 1.,
                });
                edit.captions.push(Caption {
                    text: cue.text,
                    start: cue.start,
                    end: cue.end,
                });
            }
            let frames = (edit.clips.iter().filter_map(|c| c.end).sum::<f64>() * 30.).round()
                as u32
                - (edit.clips.len() - 1) as u32 * edit.overlap();
            captions::validate(&edit.captions, frames)?;
            (
                p.session_id,
                Draft {
                    revision: self.revision,
                    edit,
                },
            )
        };
        let mut pending = Pending::default();
        for (shot, clip) in self.shots.iter().zip(&draft.edit.clips) {
            let job = {
                let state = lock.lock().unwrap();
                self.check(&state, url, session)?;
                ExportArgs {
                    composition_id: shot.composition_id.clone(),
                    filename: clip.source["exports/".len()..].into(),
                }
                .prepare(&state)?
            };
            pending = pending.render(job).await?;
        }
        let mut state = lock.lock().unwrap();
        self.check(&state, url, session)?;
        let count = draft.edit.captions.len();
        let saved = draft.apply(&mut state)?;
        pending.keep();
        Ok(json!({"revision":saved["revision"],"shots":self.shots.len(),"lines":count}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_preserves_caption_cut_and_frame_boundary() {
        let caption = Caption {
            text: "湖上的船".into(),
            start: 6.34,
            end: 6.34 + 4.88,
        };
        let saved = serde_json::to_vec(&caption).unwrap();
        let restored: Caption = serde_json::from_slice(&saved).unwrap();
        assert_eq!(caption.end, restored.end);
        for frame in 0..9000 {
            let boundary = (f64::from(frame) + 0.5) / 30.;
            let raw = serde_json::to_string(&boundary).unwrap();
            assert_eq!(serde_json::from_str::<f64>(&raw).unwrap(), boundary);
        }
    }
}
