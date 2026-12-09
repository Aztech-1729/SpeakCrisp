//! Alternate dictation engines. The default path remains transcribe.cpp.

use std::collections::HashMap;
use std::fs;
use std::io::Cursor;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use anyhow::{anyhow, bail, Result};
use base64::Engine as _;
use reqwest::multipart::{Form, Part};
use reqwest::{Client, RequestBuilder};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use specta::Type;
use tauri::AppHandle;

use crate::managers::transcription::Transcription;

const STORE: &str = "recognition_provider.json";
const SAMPLE_RATE: usize = 16_000;
const MAX_RESPONSE_BYTES: usize = 1024 * 1024;

static HTTP: LazyLock<Result<Client, reqwest::Error>> = LazyLock::new(|| client(false));
static LOOPBACK: LazyLock<Result<Client, reqwest::Error>> = LazyLock::new(|| client(true));
static SAVE_LOCK: Mutex<()> = Mutex::new(());

fn client(loopback: bool) -> Result<Client, reqwest::Error> {
    let builder = Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(90));
    if loopback {
        builder.no_proxy().build()
    } else {
        builder.build()
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum RecognitionProvider {
    #[default]
    Offline,
    #[serde(rename = "mai_25")]
    Mai25,
    #[serde(rename = "mai_2")]
    Mai2,
    #[serde(rename = "scribe_v2")]
    ScribeV2,
    #[serde(rename = "gpt_4o")]
    Gpt4o,
    #[serde(rename = "nova_3")]
    Nova3,
    OpenRouter,
    Gemini,
    Finch,
    #[serde(rename = "saaras_4")]
    Saaras4,
    LocalServer,
}

impl RecognitionProvider {
    fn credential(self) -> Option<&'static str> {
        match self {
            Self::Mai25
            | Self::Mai2
            | Self::ScribeV2
            | Self::Gpt4o
            | Self::Nova3
            | Self::OpenRouter => Some("openrouter"),
            Self::Gemini => Some("google"),
            Self::Finch => Some("murf"),
            Self::Saaras4 => Some("sarvam"),
            Self::Offline | Self::LocalServer => None,
        }
    }

    fn openrouter_model(self, custom: &str) -> Option<&str> {
        match self {
            Self::Mai25 => Some("microsoft/mai-transcribe-2.5"),
            Self::Mai2 => Some("microsoft/mai-transcribe-2"),
            Self::ScribeV2 => Some("elevenlabs/scribe-v2"),
            Self::Gpt4o => Some("openai/gpt-4o-transcribe"),
            Self::Nova3 => Some("deepgram/nova-3"),
            Self::OpenRouter => Some(custom),
            _ => None,
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Configuration {
    provider: RecognitionProvider,
    keys: HashMap<String, String>,
    port: Option<u16>,
    model: String,
    openrouter_model: String,
}

#[derive(Serialize, Type)]
pub struct RecognitionProviderStatus {
    provider: RecognitionProvider,
    configured_keys: Vec<String>,
    port: Option<u16>,
    model: String,
    openrouter_model: String,
}

impl Configuration {
    fn status(&self) -> RecognitionProviderStatus {
        RecognitionProviderStatus {
            provider: self.provider,
            configured_keys: self.keys.keys().cloned().collect(),
            port: self.port,
            model: self.model.clone(),
            openrouter_model: self.openrouter_model.clone(),
        }
    }
}

fn load_configuration(app: &AppHandle) -> Result<Configuration> {
    match fs::read(crate::portable::resolve_app_data(app, STORE)?) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes).unwrap_or_else(|_| {
            log::warn!("Invalid dictation service configuration. Using on-device recognition.");
            Configuration::default()
        })),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Configuration::default()),
        Err(error) => Err(error.into()),
    }
}

fn save_configuration(app: &AppHandle, config: &Configuration) -> Result<()> {
    let data_dir = crate::portable::app_data_dir(app)?;
    fs::create_dir_all(&data_dir)?;
    let mut pending = tempfile::NamedTempFile::new_in(&data_dir)?;
    serde_json::to_writer(pending.as_file_mut(), config)?;
    pending.as_file().sync_all()?;
    pending.persist(data_dir.join(STORE))?;
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn get_recognition_provider(app: AppHandle) -> Result<RecognitionProviderStatus, String> {
    load_configuration(&app)
        .map(|value| value.status())
        .map_err(|error| error.to_string())
}

/// The credential is saved locally. It is never returned to the webview,
/// included in a URL, or included in a diagnostic.
#[tauri::command]
#[specta::specta]
pub fn set_recognition_provider(
    app: AppHandle,
    provider: RecognitionProvider,
    api_key: Option<String>,
    port: Option<u16>,
    model: Option<String>,
) -> Result<RecognitionProviderStatus, String> {
    let _save = SAVE_LOCK.lock().unwrap_or_else(|error| error.into_inner());
    let mut current = load_configuration(&app).map_err(|error| error.to_string())?;
    if let Some(group) = provider.credential() {
        if let Some(api_key) = api_key
            .as_deref()
            .map(str::trim)
            .filter(|key| !key.is_empty())
        {
            if api_key.len() > 4096 || reqwest::header::HeaderValue::from_str(api_key).is_err() {
                return Err("The provider API key is invalid".into());
            }
            current.keys.insert(group.to_string(), api_key.to_string());
        }
        if !current.keys.contains_key(group) {
            return Err("Enter an API key for this dictation service".into());
        }
    }
    if matches!(
        provider,
        RecognitionProvider::LocalServer | RecognitionProvider::OpenRouter
    ) {
        let name = model.as_deref().map(str::trim).unwrap_or_default();
        if name.is_empty() || name.len() > 256 {
            return Err("Enter the recognizer model name".into());
        }
        if provider == RecognitionProvider::LocalServer {
            if port.unwrap_or_default() == 0 {
                return Err("Enter the local server port".into());
            }
            current.port = port;
            current.model = name.to_string();
        } else {
            current.openrouter_model = name.to_string();
        }
    }
    current.provider = provider;

    save_configuration(&app, &current).map_err(|error| error.to_string())?;
    Ok(current.status())
}

/// The recording keeps the route it started with, even when preferences
/// change while it is capturing or processing.
#[derive(Default)]
pub struct RecordingProvider(Mutex<Option<ActiveProvider>>);

impl RecordingProvider {
    pub fn set(&self, provider: Option<ActiveProvider>) {
        *self.0.lock().unwrap_or_else(|error| error.into_inner()) = provider;
    }

    pub fn take(&self) -> Option<ActiveProvider> {
        self.0
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .take()
    }
}

pub struct ActiveProvider {
    provider: RecognitionProvider,
    key: String,
    port: u16,
    model: String,
    language: Option<String>,
}

impl ActiveProvider {
    pub fn for_recording(app: &AppHandle, language: &str) -> Result<Option<Self>> {
        let config = match load_configuration(app) {
            Ok(config) => config,
            Err(error) => {
                log::warn!("Cannot read dictation service configuration: {error}");
                return Ok(None);
            }
        };
        if config.provider == RecognitionProvider::Offline {
            return Ok(None);
        }
        let key = match config.provider.credential() {
            Some(group) => config
                .keys
                .get(group)
                .cloned()
                .ok_or_else(|| anyhow!("The dictation service has no API key"))?,
            None => String::new(),
        };
        let language = match language.split(['-', '_']).next().unwrap_or_default() {
            "en" => Some("en".into()),
            "hi" => Some("hi".into()),
            _ => None,
        };
        Ok(Some(Self {
            provider: config.provider,
            key,
            port: config.port.unwrap_or_default(),
            model: if config.provider == RecognitionProvider::OpenRouter {
                config.openrouter_model
            } else {
                config.model
            },
            language,
        }))
    }

    pub async fn transcribe(self, audio: &[f32]) -> Result<Transcription> {
        if audio.is_empty() {
            return Ok(Transcription {
                text: String::new(),
                language: None,
            });
        }
        let client = if self.provider == RecognitionProvider::LocalServer {
            &LOOPBACK
        } else {
            &HTTP
        };
        let client = client
            .as_ref()
            .map_err(|_| anyhow!("Could not start the dictation HTTP client"))?;
        let limit_seconds = match self.provider {
            RecognitionProvider::Saaras4 => 30,
            // Leave room for multipart framing within the 25 MB upload limit.
            RecognitionProvider::Mai25
            | RecognitionProvider::Mai2
            | RecognitionProvider::ScribeV2
            | RecognitionProvider::Gpt4o
            | RecognitionProvider::Nova3
            | RecognitionProvider::OpenRouter => 780,
            // Inline base64 audio must fit in the provider request body.
            RecognitionProvider::Gemini => 2300,
            RecognitionProvider::Finch => 3600,
            RecognitionProvider::Offline | RecognitionProvider::LocalServer => {
                usize::MAX / SAMPLE_RATE
            }
        };
        if audio.len() > SAMPLE_RATE * limit_seconds {
            bail!("This dictation service accepts at most {limit_seconds} seconds at a time");
        }
        let response = self
            .request(client, wav_bytes(audio)?)?
            .send()
            .await
            .map_err(|error| {
                if error.is_timeout() {
                    anyhow!("The dictation service timed out")
                } else {
                    anyhow!("Could not reach the dictation service")
                }
            })?;
        if !response.status().is_success() {
            bail!(
                "The dictation service returned HTTP {}",
                response.status().as_u16()
            );
        }
        let response = bounded_json(response).await?;
        let text = transcript(self.provider, &response)?;
        // Cloud providers do not all report a consistent language identifier.
        // Leaving this unset for automatic recognition preserves code switching.
        Ok(Transcription {
            text,
            language: None,
        })
    }

    fn request(&self, client: &Client, audio: Vec<u8>) -> Result<RequestBuilder> {
        match self.provider {
            RecognitionProvider::Offline => bail!("The local model does not use HTTP"),
            RecognitionProvider::Mai25
            | RecognitionProvider::Mai2
            | RecognitionProvider::ScribeV2
            | RecognitionProvider::Gpt4o
            | RecognitionProvider::Nova3
            | RecognitionProvider::OpenRouter => {
                let model = self
                    .provider
                    .openrouter_model(&self.model)
                    .filter(|name| !name.is_empty())
                    .ok_or_else(|| anyhow!("Configure the OpenRouter model first"))?;
                Ok(client
                    .post("https://openrouter.ai/api/v1/audio/transcriptions")
                    .bearer_auth(&self.key)
                    .multipart(audio_form(
                        audio,
                        model,
                        "language",
                        self.language.as_deref(),
                    )?))
            }
            RecognitionProvider::Gemini => {
                let language =
                    self.language.as_deref().map(
                        |language| {
                            if language == "hi" {
                                "hi-IN"
                            } else {
                                "en-IN"
                            }
                        },
                    );
                let mut config = json!({"mode": "verbatim"});
                if let Some(language) = language {
                    config["language_codes"] = json!([language]);
                }
                let data = base64::engine::general_purpose::STANDARD.encode(audio);
                Ok(client
                    .post("https://generativelanguage.googleapis.com/v1beta/interactions")
                    .header("x-goog-api-key", &self.key)
                    .json(&json!({
                        "model": "gemini-3.5-transcribe",
                        "store": false,
                        "input": [{"type": "audio", "mime_type": "audio/wav", "data": data}],
                        "generation_config": {"transcription_config": config}
                    })))
            }
            RecognitionProvider::Finch => {
                let language =
                    self.language.as_deref().map(
                        |language| {
                            if language == "en" {
                                "en_IN"
                            } else {
                                "hi"
                            }
                        },
                    );
                let form = audio_form(audio, "finch_indic_1.0", "language_code", language)?
                    .text("timestamps_granularity", "none");
                Ok(client
                    .post("https://in.api.murf.ai/v1/transcription/speech-to-text")
                    .header("api-key", &self.key)
                    .multipart(form))
            }
            RecognitionProvider::Saaras4 => {
                let language =
                    self.language.as_deref().map(
                        |language| {
                            if language == "hi" {
                                "hi-IN"
                            } else {
                                "en-IN"
                            }
                        },
                    );
                let form = audio_form(audio, "saaras:v4", "language_code", language)?
                    .text("mode", "codemix");
                Ok(client
                    .post("https://api.sarvam.ai/speech-to-text")
                    .header("api-subscription-key", &self.key)
                    .multipart(form))
            }
            RecognitionProvider::LocalServer => {
                if self.port == 0 || self.model.is_empty() {
                    bail!("Configure the local dictation server first");
                }
                Ok(client
                    .post(format!(
                        "http://127.0.0.1:{}/v1/audio/transcriptions",
                        self.port
                    ))
                    .multipart(audio_form(
                        audio,
                        &self.model,
                        "language",
                        self.language.as_deref(),
                    )?))
            }
        }
    }
}

fn audio_form(
    audio: Vec<u8>,
    model: &str,
    language_field: &'static str,
    language: Option<&str>,
) -> Result<Form> {
    let file = Part::bytes(audio)
        .file_name("dictation.wav")
        .mime_str("audio/wav")?;
    let form = Form::new()
        .text("model", model.to_string())
        .part("file", file);
    Ok(match language {
        Some(value) => form.text(language_field, value.to_string()),
        None => form,
    })
}

fn wav_bytes(audio: &[f32]) -> Result<Vec<u8>> {
    let mut bytes = Cursor::new(Vec::with_capacity(audio.len() * 2 + 44));
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: SAMPLE_RATE as u32,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut wav = hound::WavWriter::new(&mut bytes, spec)?;
    for &sample in audio {
        wav.write_sample((sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16)?;
    }
    wav.finalize()?;
    Ok(bytes.into_inner())
}

async fn bounded_json(mut response: reqwest::Response) -> Result<Value> {
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| anyhow!("Could not read the dictation service response"))?
    {
        if body.len() + chunk.len() > MAX_RESPONSE_BYTES {
            bail!("The dictation service response is too large");
        }
        body.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&body).map_err(|_| anyhow!("The dictation service did not return JSON"))
}

fn transcript(provider: RecognitionProvider, response: &Value) -> Result<String> {
    let text = match provider {
        RecognitionProvider::Gemini => response["steps"].as_array().and_then(|steps| {
            let parts: Vec<_> = steps
                .iter()
                .filter(|step| step["type"] == "model_output")
                .filter_map(|step| step["content"].as_array())
                .flatten()
                .filter(|part| part["type"] == "text")
                .filter_map(|part| part["text"].as_str())
                .collect();
            (!parts.is_empty()).then(|| parts.join(" "))
        }),
        RecognitionProvider::Saaras4 => response["transcript"].as_str().map(str::to_owned),
        _ => response["text"].as_str().map(str::to_owned),
    };
    text.map(|value| value.trim().to_owned())
        .ok_or_else(|| anyhow!("The dictation service did not return a transcript"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    #[test]
    fn providers_with_numbers_use_the_frontend_names() {
        for (name, provider) in [
            ("mai_25", RecognitionProvider::Mai25),
            ("mai_2", RecognitionProvider::Mai2),
            ("scribe_v2", RecognitionProvider::ScribeV2),
            ("gpt_4o", RecognitionProvider::Gpt4o),
            ("nova_3", RecognitionProvider::Nova3),
            ("saaras_4", RecognitionProvider::Saaras4),
        ] {
            assert_eq!(serde_json::to_value(provider).unwrap(), name);
        }
    }

    #[test]
    fn cloud_requests_use_the_selected_service_and_credential_header() {
        for (provider, host, header, value) in [
            (
                RecognitionProvider::OpenRouter,
                "openrouter.ai",
                "authorization",
                "Bearer qa-token",
            ),
            (
                RecognitionProvider::Gemini,
                "generativelanguage.googleapis.com",
                "x-goog-api-key",
                "qa-token",
            ),
            (
                RecognitionProvider::Finch,
                "in.api.murf.ai",
                "api-key",
                "qa-token",
            ),
            (
                RecognitionProvider::Saaras4,
                "api.sarvam.ai",
                "api-subscription-key",
                "qa-token",
            ),
        ] {
            let recognizer = ActiveProvider {
                provider,
                key: "qa-token".into(),
                port: 0,
                model: "microsoft/mai-transcribe-2.5".into(),
                language: Some("hi".into()),
            };
            let request = recognizer
                .request(&Client::new(), wav_bytes(&[0.0]).unwrap())
                .unwrap()
                .build()
                .unwrap();
            assert_eq!(request.url().scheme(), "https");
            assert_eq!(request.url().host_str(), Some(host));
            assert_eq!(request.headers()[header], value);
            assert!(!request.url().as_str().contains("qa-token"));
            if provider == RecognitionProvider::Gemini {
                let body: Value =
                    serde_json::from_slice(request.body().unwrap().as_bytes().unwrap()).unwrap();
                assert_eq!(body["store"], false);
                assert_eq!(
                    body["generation_config"]["transcription_config"]["language_codes"][0],
                    "hi-IN"
                );
            }
        }
    }

    #[test]
    fn gemini_reads_only_model_output() {
        let reply = json!({"steps": [
            {"type": "thought", "content": [{"type": "text", "text": "ignore"}]},
            {"type": "model_output", "content": [
                {"type": "text", "text": "नमस्ते"},
                {"type": "text", "text": "SpeakCrisp"}
            ]}
        ]});
        assert_eq!(
            transcript(RecognitionProvider::Gemini, &reply).unwrap(),
            "नमस्ते SpeakCrisp"
        );
        assert!(transcript(RecognitionProvider::Gemini, &json!({"steps": []})).is_err());
    }

    #[test]
    fn loopback_transcribes_pcm_wav_with_no_credential() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut connection, _) = listener.accept().unwrap();
            connection
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut request = Vec::new();
            let mut buffer = [0; 4096];
            loop {
                let read = connection.read(&mut buffer).unwrap();
                assert_ne!(read, 0);
                request.extend_from_slice(&buffer[..read]);
                let Some(split) = request.windows(4).position(|bytes| bytes == b"\r\n\r\n") else {
                    continue;
                };
                let headers = std::str::from_utf8(&request[..split]).unwrap();
                assert!(headers.starts_with("POST /v1/audio/transcriptions HTTP/1.1"));
                assert!(!headers.to_ascii_lowercase().contains("authorization:"));
                let content_length = headers
                    .lines()
                    .find_map(|line| {
                        let (name, value) = line.split_once(':')?;
                        name.eq_ignore_ascii_case("content-length")
                            .then(|| value.trim().parse::<usize>().unwrap())
                    })
                    .unwrap();
                if request.len() >= split + 4 + content_length {
                    break;
                }
            }
            let wav_start = request
                .windows(4)
                .position(|window| window == b"RIFF")
                .unwrap();
            let mut wav = hound::WavReader::new(&request[wav_start..]).unwrap();
            assert_eq!(wav.spec().sample_rate, 16_000);
            assert_eq!(wav.spec().channels, 1);
            assert_eq!(
                wav.samples::<i16>().collect::<Result<Vec<_>, _>>().unwrap(),
                [0, 16_384, -16_384]
            );
            assert!(request.windows(9).any(|window| window == b"qa-model!"));
            let answer = r#"{"text":"hello नमस्ते"}"#;
            write!(connection, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}", answer.len()).unwrap();
        });
        let provider = ActiveProvider {
            provider: RecognitionProvider::LocalServer,
            key: String::new(),
            port,
            model: "qa-model!".into(),
            language: Some("hi".into()),
        };
        let result = tauri::async_runtime::block_on(provider.transcribe(&[0.0, 0.5, -0.5]));
        assert_eq!(result.unwrap().text, "hello नमस्ते");
        server.join().unwrap();
    }
}
