//! Volcengine Seed TTS 2.0, HTTP chunked V3. Only send the selected line.
use super::Utterance;
use anyhow::{bail, ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use reqwest::{header::HeaderValue, Client};
use serde::Deserialize;
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use uuid::Uuid;

pub(super) const KEY: &str = "STORYSEED_DOUBAO_API_KEY";
const ENDPOINT: &str = "https://openspeech.bytedance.com/api/v3/tts/unidirectional";
const RESOURCE: &str = "seed-tts-2.0";
const RATE: u32 = 24_000;
const MAX_PCM: usize = RATE as usize * 2 * 30;
const MAX_BODY: usize = 4 * 1024 * 1024;

// Starter list only. Availability depends on the user's Volcengine account.
const PRESETS: &[(&str, &str)] = &[
    ("zh_female_vv_uranus_bigtts", "Vivi"),
    ("zh_female_xiaohe_uranus_bigtts", "小何"),
    ("zh_male_m191_uranus_bigtts", "云舟"),
    ("zh_male_taocheng_uranus_bigtts", "小天"),
    ("zh_male_liufei_uranus_bigtts", "刘飞"),
    ("zh_female_shuangkuaisisi_uranus_bigtts", "爽快思思"),
    ("zh_female_tianmeixiaoyuan_uranus_bigtts", "甜美小源"),
    ("zh_female_tianmeitaozi_uranus_bigtts", "甜美桃子"),
    ("zh_female_linjianvhai_uranus_bigtts", "邻家女孩"),
    ("zh_female_qingxinnvsheng_uranus_bigtts", "清新女声"),
    ("zh_female_liuchangnv_uranus_bigtts", "流畅女声"),
    ("zh_female_meilinvyou_uranus_bigtts", "魅力女友"),
];

pub(super) fn valid_voice(id: &str) -> bool {
    (1..=80).contains(&id.len())
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && (id.ends_with("_uranus_bigtts")
            || id.ends_with("_saturn_bigtts")
            || (id.starts_with("saturn_") && id.ends_with("_tob")))
}

fn api_key() -> Option<HeaderValue> {
    let key = std::env::var(KEY).ok()?;
    let mut header = HeaderValue::from_str(key.trim()).ok()?;
    header.set_sensitive(true);
    (!header.is_empty()).then_some(header)
}

pub(super) fn status() -> Value {
    json!({"configured":api_key().is_some(),"cloud":true,"resource":RESOURCE,
           "requires_consent":true,"voices":PRESETS})
}

fn payload(line: &Utterance) -> Value {
    let mut params = json!({
        "text":line.text, "speaker":line.voice,
        "audio_params":{"format":"pcm","sample_rate":RATE,
            "speech_rate":(line.speed.unwrap_or(1.)*100.).round() as i32 - 100}
    });
    if let Some(style) = &line.style {
        params["additions"] = Value::String(json!({"context_texts":[style]}).to_string());
    }
    json!({"user":{"uid":"storyseed"},"req_params":params})
}

#[derive(Deserialize)]
struct Event {
    code: i64,
    data: Option<String>,
}

// JSON records are independent of transport chunk boundaries. Never return
// provider messages or the raw response (either may echo customer data).
fn decode(body: &[u8]) -> Result<Vec<u8>> {
    let mut pcm = Vec::new();
    let mut done = false;
    for event in serde_json::Deserializer::from_slice(body).into_iter::<Event>() {
        ensure!(!done, "unexpected data after Doubao completion");
        let event = event.map_err(|_| anyhow::anyhow!("invalid Doubao response"))?;
        match event.code {
            0 => {
                if let Some(data) = event.data {
                    let bytes = STANDARD.decode(data).context("invalid Doubao audio")?;
                    ensure!(pcm.len() + bytes.len() < MAX_PCM, "Doubao audio too long");
                    pcm.extend(bytes);
                }
            }
            20000000 => done = true,
            code => bail!("Doubao error {code}, check voice, access and quota"),
        }
    }
    ensure!(done, "incomplete Doubao response");
    ensure!(
        pcm.len() >= RATE as usize / 5
            && pcm.len() % 2 == 0
            && !pcm.starts_with(b"RIFF")
            && pcm
                .chunks_exact(2)
                .any(|s| i16::from_le_bytes([s[0], s[1]]).unsigned_abs() > 32),
        "invalid or silent Doubao audio"
    );

    let size = pcm.len() as u32;
    let mut wav = Vec::with_capacity(44 + pcm.len());
    wav.extend(b"RIFF");
    wav.extend((36 + size).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend([1, 0, 1, 0]);
    wav.extend(RATE.to_le_bytes());
    wav.extend((2 * RATE).to_le_bytes());
    wav.extend([2, 0, 16, 0]);
    wav.extend(b"data");
    wav.extend(size.to_le_bytes());
    wav.extend(pcm);
    Ok(wav)
}

async fn fetch(client: &Client, url: &str, key: &HeaderValue, line: &Utterance) -> Result<Vec<u8>> {
    let mut response = client
        .post(url)
        .header("X-Api-Key", key.clone())
        .header("X-Api-Resource-Id", RESOURCE)
        .header("X-Api-Request-Id", Uuid::new_v4().to_string())
        .json(&payload(line))
        .send()
        .await
        .context("could not contact Doubao")?;
    ensure!(
        response.status().is_success(),
        "Doubao HTTP {}, check API key, service and quota",
        response.status().as_u16()
    );
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .context("Doubao stream interrupted")?
    {
        ensure!(
            body.len() + chunk.len() <= MAX_BODY,
            "Doubao response too large"
        );
        body.extend(chunk);
    }
    decode(&body)
}

pub(super) async fn run(lines: &[Utterance]) -> Result<(Vec<Vec<u8>>, Value)> {
    let key = api_key()
        .context("configure STORYSEED_DOUBAO_API_KEY in the launcher and restart StorySeed")?;
    let client = Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(60))
        .build()?;
    let mut waves = vec![];
    let mut times = vec![];
    for (i, line) in lines.iter().enumerate() {
        let start = Instant::now();
        let wav = fetch(&client, ENDPOINT, &key, line)
            .await
            .with_context(|| {
                format!(
                    "Doubao request {} failed, charges may apply to attempted lines",
                    i + 1
                )
            })?;
        let seconds = super::duration(&wav)?;
        times.push(json!({"seconds":seconds,"raw_seconds":seconds,"synthesis_seconds":start.elapsed().as_secs_f64()}));
        waves.push(wav);
    }
    Ok((waves, json!({"load_seconds":0,"lines":times})))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::speech::{duration, Dialogue};
    use axum::{http::HeaderMap, routing::post, Json, Router};

    fn request() -> Dialogue {
        serde_json::from_value(json!({
            "engine":"doubao", "voices":{"girl":PRESETS[0].0},
            "lines":[{"text":"下雨了！","character":"girl","style":"说慢一点","speed":0.95}]
        }))
        .unwrap()
    }

    #[test]
    fn strict_voice_ids_and_model_settings() {
        let mut d = request();
        assert!(!d.allow_cloud);
        for (id, _) in PRESETS {
            assert!(valid_voice(id));
        }
        for id in [
            "",
            "vivian",
            "../a_uranus_bigtts",
            "zh_female_x_moon_bigtts",
            "a\n_uranus_bigtts",
        ] {
            assert!(!valid_voice(id));
        }
        let first = d.validate().unwrap();
        d.lines[0].speed = Some(0.951);
        assert_eq!(first, d.validate().unwrap());
        d.lines[0].style = None;
        assert_ne!(first, d.validate().unwrap());
        d.lines[0].seed = Some(42);
        assert!(d.validate().is_err());
        d.lines[0].seed = None;
        d.lines[0].polish = Some(true);
        assert!(d.validate().is_err());
    }

    #[tokio::test]
    async fn mock_http_sends_only_voice_inputs_and_reassembles_pcm() {
        let app=Router::new().route("/",post(|headers:HeaderMap, Json(body):Json<Value>| async move {
            assert_eq!(headers["x-api-key"],"test-only");
            assert_eq!(headers["x-api-resource-id"],"seed-tts-2.0");
            Uuid::parse_str(headers["x-api-request-id"].to_str().unwrap()).unwrap();
            assert_eq!(body,json!({"user":{"uid":"storyseed"},"req_params":{
                "text":"下雨了！","speaker":PRESETS[0].0,
                "audio_params":{"format":"pcm","sample_rate":24000,"speech_rate":-5},
                "additions":json!({"context_texts":["说慢一点"]}).to_string()
            }}));
            let frame=json!({"code":0,"data":STANDARD.encode(700i16.to_le_bytes().repeat(12000))});
            format!("{frame}\r\n{{\"code\":0,\"data\":null}}\n{frame}{{\"code\":20000000,\"data\":null}}")
        }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let client = Client::builder().no_proxy().build().unwrap();
        let wav = fetch(
            &client,
            &url,
            &HeaderValue::from_static("test-only"),
            &request().validate().unwrap()[0],
        )
        .await
        .unwrap();
        server.abort();
        assert_eq!(duration(&wav).unwrap(), 1.);
        assert_eq!(&wav[44..], 700i16.to_le_bytes().repeat(24000));
    }

    #[test]
    fn rejects_partial_or_corrupt_audio_without_echoing_errors() {
        let error = decode(br#"{"code":45000000,"message":"private"}"#)
            .unwrap_err()
            .to_string();
        assert!(error.contains("45000000") && !error.contains("private"));
        for body in [
            r#"{"code":0,"data":"AQI="}"#,
            r#"{"code":20000000}"#,
            r#"{"code":0,"data":"!"}"#,
            "<html>",
        ] {
            assert!(decode(body.as_bytes()).is_err());
        }
        for audio in [vec![0; 4800], vec![42; 4801], vec![42; MAX_PCM]] {
            let frame = json!({"code":0,"data":STANDARD.encode(audio)});
            assert!(decode(format!("{frame}\n{{\"code\":20000000}}").as_bytes()).is_err());
        }
    }
}
