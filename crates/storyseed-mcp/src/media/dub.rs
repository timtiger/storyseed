//! Optimistic dialogue edit. Render a detached timeline before
//! switching the project to a fresh clip. Never overwrite an existing export.
use super::{source, Draft};
use crate::{
    motion::{ExportArgs, Timeline},
    speech, studio, ProjectContext, ServerState,
};
use anyhow::{ensure, Context, Result};
use rmcp::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    sync::Mutex,
};
use uuid::Uuid;

pub(super) fn key(t: &Timeline, revision: impl Hash) -> Result<String> {
    let mut h = DefaultHasher::new();
    revision.hash(&mut h);
    serde_json::to_vec(t)?.hash(&mut h);
    Ok(format!("{:x}", h.finish()))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Target {
    composition_id: String,
    /// Saved edit revision from get_media.
    revision: u64,
    /// Matching canvas animation token from get_media.
    animation: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Replace {
    #[serde(flatten)]
    target: Target,
    /// Zero-based index in the canvas dialogue.
    line: usize,
    /// Actor ID for the replacement line.
    character: String,
    /// WAV asset from synthesize_dialogue.
    source: String,
}

pub(super) fn take<'a>(p: &'a ProjectContext, id: &str) -> Result<(&'a str, f64)> {
    let voice = p
        .assets
        .get(id)
        .and_then(|a| a.speech.as_ref())
        .context("请选择合成的对白录音")?;
    let path = source(p, id)?;
    ensure!(fs::metadata(&path)?.len() <= 2_880_044, "对白文件过大");
    Ok((&voice.text, speech::duration(&fs::read(path)?)?))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Retake {
    #[serde(flatten)]
    target: Target,
    /// Full timeline from get_composition_info with the same fps, frames and dialogue.
    timeline: Timeline,
}

impl Target {
    pub(crate) fn read(&self, state: &ServerState, url: &str) -> Result<Timeline> {
        let (t, d) = self.current(state, Some(url))?;
        self.linked_clip(state.project()?, d)?;
        Ok(t.clone().authored())
    }

    fn linked_clip(&self, p: &ProjectContext, d: &Draft) -> Result<usize> {
        d.edit.linked_lines(p)?;
        d.edit
            .clips
            .iter()
            .position(|clip| clip.shot.as_ref() == Some(&self.composition_id))
            .context("请先将此动画组合为关联镜头")
    }

    fn current<'a>(
        &self,
        state: &'a ServerState,
        url: Option<&str>,
    ) -> Result<(&'a Timeline, &'a Draft)> {
        let p = state.project()?;
        studio::check(p, url)?;
        let timeline = p
            .compositions
            .get(&self.composition_id)
            .and_then(|c| c.timeline.as_ref())
            .context("请先选择动画镜头")?;
        let draft = p.edit.as_ref().context("请先保存剪辑")?;
        ensure!(
            draft.revision == self.revision
                && key(timeline, state.store.get(&self.composition_id)?.revision)?
                    == self.animation,
            "镜头或剪辑已变化，请重新载入后再试"
        );
        Ok((timeline, draft))
    }
}

impl Retake {
    fn check(&self, p: &ProjectContext, t: &Timeline, d: &Draft) -> Result<usize> {
        ensure!(
            t.same_cut(&self.timeline),
            "重拍动作需保留原帧率、帧数和对白。替换录音请用 replace_dialogue"
        );
        self.target.linked_clip(p, d)
    }

    pub(crate) fn preview(
        &self,
        state: &ServerState,
        url: Option<&str>,
        frame: u32,
    ) -> Result<Vec<u8>> {
        let (t, d) = self.target.current(state, url)?;
        self.check(state.project()?, t, d)?;
        self.timeline
            .sample(state, &self.target.composition_id, frame)
    }

    pub(crate) async fn apply(self, lock: &Mutex<ServerState>, url: Option<&str>) -> Result<Value> {
        self.target
            .update(lock, url, |p, t, d| {
                let clip = self.check(p, t, d)?;
                *t = self.timeline.clone().authored();
                Ok(clip)
            })
            .await
    }
}

impl Replace {
    fn revise(
        &self,
        project: &ProjectContext,
        t: &mut Timeline,
        draft: &mut Draft,
    ) -> Result<usize> {
        let e = &mut draft.edit;
        let n = t.dialogue.len();
        ensure!(
            self.line < n && t.actor_ids().contains(&self.character.as_str()),
            "对白或角色不存在"
        );
        let linked = e.linked_lines(project)? > 0;
        let clip = if linked {
            e.clips
                .iter()
                .position(|c| c.shot.as_ref() == Some(&self.target.composition_id))
                .context("这个动画不在当前剪辑中")?
        } else {
            0
        };
        ensure!(
            linked
                || (e.clips.len() == 1
                    && e.clips[0].start == 0.
                    && e.clips[0].end.is_none()
                    && e.clips[0].source.starts_with("exports/")
                    && e.clips[0].source.to_ascii_lowercase().ends_with(".mp4")),
            "请使用关联镜头剪辑或一段完整的动画 MP4"
        );
        let mut base = 0;
        for c in &e.clips[..clip] {
            let id = c.shot.as_ref().context("missing shot")?;
            base += project.compositions[id]
                .timeline
                .as_ref()
                .context("missing timeline")?
                .dialogue
                .len();
        }
        ensure!(
            linked || (e.audio.is_none() && e.tracks.len() >= n && e.captions.len() == n),
            "请保留与对白一一对应的音轨和字幕"
        );
        let (text, new) = take(project, &self.source)?;
        let mut previous = 0.;
        let mut old = 0.;
        let close = |a: f64, b: f64| (a - b).abs() < 1e-6;
        for (i, line) in t.dialogue.iter().enumerate() {
            let track = &e.tracks[base + i];
            let caption = &e.captions[base + i];
            let (original, seconds) = take(project, &line.source)?;
            ensure!(
                linked
                    || (line.delay + 1e-6 >= previous
                        && track.source == line.source
                        && track.start == 0.
                        && close(track.delay, line.delay)
                        && close(caption.start, line.delay)
                        && close(caption.end, line.delay + seconds)),
                "第 {} 句有时间或素材冲突，未覆盖手动修改",
                i + 1
            );
            if i == self.line {
                ensure!(
                    caption.text == original,
                    "这句字幕已单独修改，请先核对，原字幕已保留"
                );
                old = seconds;
            }
            previous = line.delay + seconds;
        }
        let start = t.dialogue[self.line].delay;
        t.retime(start, old, new)?;
        for i in self.line..n {
            let line = &mut t.dialogue[i];
            let caption = &mut e.captions[base + i];
            if i == self.line {
                line.source.clone_from(&self.source);
                line.character.clone_from(&self.character);
                e.tracks[base + i].source.clone_from(&self.source);
                caption.text = text.into();
                caption.end = start + new;
            } else {
                line.delay += new - old;
                e.tracks[base + i].delay = line.delay;
                caption.start = line.delay;
                caption.end += new - old;
            }
        }
        Ok(clip)
    }

    pub(crate) async fn apply(self, lock: &Mutex<ServerState>, url: Option<&str>) -> Result<Value> {
        self.target
            .update(lock, url, |p, t, d| self.revise(p, t, d))
            .await
    }
}

impl Target {
    async fn update(
        &self,
        lock: &Mutex<ServerState>,
        url: Option<&str>,
        revise: impl FnOnce(&ProjectContext, &mut Timeline, &mut Draft) -> Result<usize> + Send,
    ) -> Result<Value> {
        static SLOT: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);
        let _permit = SLOT.try_acquire().context("已有镜头正在更新")?;
        let filename = format!("dub-{}.mp4", Uuid::new_v4());
        let (session, timeline, draft, job) = {
            let state = lock.lock().unwrap();
            let (t, d) = self.current(&state, url)?;
            let (mut t, mut d) = (t.clone(), d.clone());
            let p = state.project()?;
            let clip = revise(p, &mut t, &mut d)?;
            let req = ExportArgs {
                composition_id: self.composition_id.clone(),
                filename: filename.clone(),
            };
            let job = req
                .prepare_timeline(&state, Some(&t))
                .context("请检查镜头时长和动作")?;
            d.edit.clips[clip].source = format!("exports/{filename}");
            (p.session_id, t, d, job)
        };
        let pending = super::sequence::Pending::default().render(job).await?;
        let mut state = lock.lock().unwrap();
        ensure!(state.project()?.session_id == session, "工程已切换");
        self.current(&state, url)?;
        let old = state
            .project_mut()?
            .compositions
            .get_mut(&self.composition_id)
            .context("镜头已删除")?
            .timeline
            .replace(timeline);
        let saved = (|| {
            let mut draft = draft;
            if draft.edit.clips.iter().any(|c| c.shot.is_some()) {
                draft.edit.reflow(state.project()?)?;
            }
            draft.apply(&mut state)
        })();
        if saved.is_err() {
            state
                .project_mut()?
                .compositions
                .get_mut(&self.composition_id)
                .context("镜头已删除")?
                .timeline = old;
        }
        let revision = saved?["revision"].clone();
        pending.keep();
        Ok(json!({"revision":revision,"clip":format!("exports/{filename}")}))
    }
}
