//! Opt-in loopback companion. Closing the project drops its listener.
use crate::{media, motion, ServerState};
use anyhow::{ensure, Result};
use axum::{
    body::Bytes,
    extract::{DefaultBodyLimit, Query, Request, State},
    http::StatusCode,
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use tower_http::services::ServeFile;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub(super) struct Session {
    url: String,
    focus: Option<Value>,
    serial: u64,
    _alive: tokio::sync::watch::Sender<()>,
}

// Transient playhead for the companion window. Browser scrubbing never
// changes the project, nor does it send a new focus event to other viewers.
pub(super) fn focus(state: &mut ServerState, id: &str, frame: Option<u32>) {
    if let Some(session) = state.project.as_mut().and_then(|p| p.studio.as_mut()) {
        session.serial += 1;
        session.focus = Some(json!({"serial":session.serial,"id":id,"frame":frame}));
    }
}
#[derive(Clone)]
struct Studio {
    state: Arc<Mutex<ServerState>>,
    url: String,
}
impl Studio {
    fn with<T>(&self, f: impl FnOnce(&mut ServerState) -> Result<T>) -> Result<T> {
        let mut state = self.state.lock().unwrap();
        check(state.project()?, Some(&self.url))?;
        f(&mut state)
    }
}
pub(super) fn check(project: &crate::ProjectContext, url: Option<&str>) -> Result<()> {
    if let Some(url) = url {
        ensure!(
            project.studio.as_ref().is_some_and(|s| s.url == url),
            "studio closed"
        );
    }
    Ok(())
}
async fn audition(
    State(studio): State<Studio>,
    Json(args): Json<crate::speech::Dialogue>,
) -> Response {
    reply(crate::speech::synthesize(&studio.state, args, Some(&studio.url)).await)
}
async fn arrange(
    State(studio): State<Studio>,
    Json(args): Json<media::sequence::Arrange>,
) -> Response {
    reply(studio.with(|s| args.preview(s)))
}
async fn assemble(
    State(studio): State<Studio>,
    Json(args): Json<media::sequence::Assemble>,
) -> Response {
    reply(args.apply(&studio.state, Some(&studio.url)).await)
}
async fn replace_line(
    State(studio): State<Studio>,
    Json(args): Json<media::dub::Replace>,
) -> Response {
    reply(args.apply(&studio.state, Some(&studio.url)).await)
}

async fn read_shot(State(studio): State<Studio>, Json(args): Json<media::dub::Target>) -> Response {
    reply(studio.with(|s| args.read(s, &studio.url)))
}

#[derive(Deserialize)]
struct Sample {
    frame: u32,
    shot: media::dub::Retake,
}

async fn sample(State(studio): State<Studio>, Json(args): Json<Sample>) -> Response {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let result = tokio::task::spawn_blocking(move || {
        let png = studio.with(|s| args.shot.preview(s, Some(&studio.url), args.frame))?;
        Ok(json!({"image":STANDARD.encode(png)}))
    })
    .await;
    reply(result.unwrap_or_else(|e| Err(e.into())))
}

async fn retake(State(studio): State<Studio>, Json(args): Json<media::dub::Retake>) -> Response {
    reply(args.apply(&studio.state, Some(&studio.url)).await)
}
fn reply(result: Result<impl serde::Serialize>) -> Response {
    match result {
        Ok(data) => Json(data).into_response(),
        Err(error) => (
            StatusCode::BAD_REQUEST,
            Json(json!({"error":format!("{error:#}")})),
        )
            .into_response(),
    }
}
async fn info(State(studio): State<Studio>) -> Response {
    reply(studio.with(|s| {
        let mut data = media::info(s)?;
        if let Some(focus) = s.project()?.studio.as_ref().and_then(|v| v.focus.as_ref()) {
            data["focus"] = focus.clone();
        }
        Ok(data)
    }))
}
async fn save(State(studio): State<Studio>, Json(draft): Json<media::Draft>) -> Response {
    reply(studio.with(|s| draft.apply(s)))
}
async fn convert(State(studio): State<Studio>, Json(args): Json<media::Convert>) -> Response {
    reply(media::convert(studio.with(|s| args.prepare(s))).await)
}
async fn export(State(studio): State<Studio>, Json(args): Json<media::ExportEdit>) -> Response {
    reply(media::export(studio.with(|s| args.prepare(s))).await)
}
async fn rough_cut(State(studio): State<Studio>, Json(draft): Json<media::Draft>) -> Response {
    match media::preview(studio.with(|s| draft.preview(s))).await {
        Ok(bytes) => ([("content-type", "video/mp4")], bytes).into_response(),
        Err(error) => reply(Err::<Value, _>(error)),
    }
}

#[derive(Deserialize)]
struct Upload {
    name: String,
}
async fn import(State(studio): State<Studio>, Query(q): Query<Upload>, bytes: Bytes) -> Response {
    let result =
        tokio::task::spawn_blocking(move || studio.with(|s| media::import(s, q.name, &bytes)))
            .await;
    reply(result.unwrap_or_else(|e| Err(e.into())))
}

#[derive(Deserialize)]
struct Media {
    source: String,
}
async fn play(
    State(studio): State<Studio>,
    Query(args): Query<Media>,
    request: Request,
) -> Response {
    let Ok(path) = studio.with(|s| media::source(s.project()?, &args.source)) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    // Range support allows seeking without loading an entire movie into memory.
    ServeFile::new(path)
        .try_call(request)
        .await
        .map_err(|_| StatusCode::NOT_FOUND)
        .into_response()
}
#[derive(Deserialize)]
struct Page {
    id: String,
    frame: Option<u32>,
}
async fn preview(State(studio): State<Studio>, Query(args): Query<Page>) -> Response {
    let result = tokio::task::spawn_blocking(move || {
        studio.with(|s| {
            if let Some(frame) = args.frame {
                let request = motion::FrameArgs {
                    composition_id: args.id,
                    frame,
                    timeline: None,
                };
                Ok(request.preview(s)?.1)
            } else {
                Ok(s.store.get(&args.id)?.preview_png(960)?.0)
            }
        })
    })
    .await;
    match result {
        Ok(Ok(bytes)) => ([("content-type", "image/png")], bytes).into_response(),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}
async fn local_request(host: String, req: Request, next: Next) -> Response {
    let headers = req.headers();
    let valid = headers.get("host").is_some_and(|h| h == host.as_str())
        && headers
            .get("origin")
            .is_none_or(|v| v == format!("http://{host}").as_str());
    if !valid {
        return StatusCode::FORBIDDEN.into_response();
    }
    let mut response = next.run(req).await;
    const POLICY: &str = concat!(
        "default-src 'self'; media-src 'self' blob:; img-src 'self' data:; ",
        "script-src 'unsafe-inline'; style-src 'unsafe-inline'; frame-ancestors 'none'; ",
        "base-uri 'none'; object-src 'none'; form-action 'none'"
    );
    for (name, value) in [
        ("cache-control", "no-store"),
        ("referrer-policy", "no-referrer"),
        ("x-content-type-options", "nosniff"),
        ("cross-origin-resource-policy", "same-origin"),
        ("content-security-policy", POLICY),
    ] {
        response.headers_mut().insert(name, value.parse().unwrap());
    }
    response
}

pub(super) async fn start(state: Arc<Mutex<ServerState>>) -> Result<Value> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let host = listener.local_addr()?.to_string();
    let key = format!("/{}", Uuid::new_v4());
    let url = format!("http://{host}{key}/");
    let (tx, mut rx) = tokio::sync::watch::channel(());
    {
        let mut s = state.lock().unwrap();
        let slot = &mut s.project_mut()?.studio;
        if let Some(session) = slot {
            return Ok(json!({"url":session.url}));
        }
        *slot = Some(Session {
            url: url.clone(),
            focus: None,
            serial: 0,
            _alive: tx,
        });
    }
    let router = Router::new()
        .route(
            &format!("{key}/"),
            get(|| async { Html(include_str!("../../../apps/studio/index.html")) }),
        )
        .route(
            &format!("{key}/chameleon.png"),
            get(|| async {
                (
                    [("content-type", "image/png")],
                    Bytes::from_static(include_bytes!("../../../apps/studio/chameleon.png")),
                )
            }),
        )
        .route(&format!("{key}/state"), get(info))
        .route(&format!("{key}/preview"), get(preview))
        .route(&format!("{key}/media"), get(play))
        .route(&format!("{key}/edit"), post(save))
        .route(&format!("{key}/audition"), post(audition))
        .route(&format!("{key}/assemble"), post(assemble))
        .route(&format!("{key}/arrange"), post(arrange))
        .route(&format!("{key}/replace-line"), post(replace_line))
        .route(&format!("{key}/read-shot"), post(read_shot))
        .route(&format!("{key}/sample-shot"), post(sample))
        .route(&format!("{key}/retake"), post(retake))
        .route(&format!("{key}/rough-cut"), post(rough_cut))
        .route(
            &format!("{key}/import"),
            post(import).layer(DefaultBodyLimit::max(64 * 1024 * 1024)),
        )
        .route(&format!("{key}/export"), post(export))
        .route(&format!("{key}/convert"), post(convert))
        .layer(middleware::from_fn(move |req: Request, next: Next| {
            local_request(host.clone(), req, next)
        }))
        .with_state(Studio {
            state,
            url: url.clone(),
        });
    tokio::spawn(async move {
        let _ = axum::serve(listener, router)
            .with_graceful_shutdown(async move {
                let _ = rx.changed().await;
            })
            .await;
    });
    Ok(json!({"url":url}))
}
