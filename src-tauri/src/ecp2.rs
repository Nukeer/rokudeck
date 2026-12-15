//! [realtime] Eventos em tempo real via ECP-2 (experimental, desligado por padrão).
//!
//! O ECP-2 é o protocolo WebSocket (não documentado oficialmente) usado pelo
//! app móvel da Roku: `ws://<ip>:8060/ecp-session`, subprotocolo `ecp-2`.
//! Detalhes, fontes e limitações em `docs/ecp2.md`.
//!
//! - Com `realtime.enabled`, um supervisor mantém uma conexão por dispositivo
//!   conhecido (IP válido): autentica (desafio/resposta público, ver
//!   [`auth_response`]), assina eventos (`request-events`) e, a cada evento
//!   relevante (app aberto/fechado, player, energia), relê o app ativo e o
//!   player pela própria conexão e emite `device-status-changed`
//!   (`{ serial, status }`, o mesmo [`DeviceStatus`] de `get_status`).
//! - Reconexão com backoff exponencial ([`backoff_delay`]), heartbeat por ping
//!   WebSocket ([`HEARTBEAT_EVERY`] / [`SILENCE_TIMEOUT`]) e encerramento
//!   limpo (frame Close) ao desligar a opção ou quando o IP muda.
//! - O estado de cada conexão vai para o frontend em `realtime-status-changed`
//!   (lista completa de [`RealtimeStatus`]); sem conexão, o frontend volta ao
//!   polling normal sozinho.
//! - SÓ LEITURA: [`ALLOWED_REQUESTS`] lista tudo o que este módulo envia à TV
//!   (autenticação, assinatura de eventos e consultas). Nenhum comando de tecla,
//!   launch, entrada ou energia passa pelo ECP-2.

use std::collections::{BTreeMap, HashMap};
use std::net::Ipv4Addr;
use std::sync::Mutex;
use std::time::Duration;

use base64::Engine;
use futures::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha1::{Digest, Sha1};
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::watch;
use tokio::time::Instant;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;

use crate::ecp::{self, DeviceStatus};
use crate::known::KnownDevices;
use crate::settings::SettingsState;

/// Caminho do WebSocket na porta do ECP (8060).
pub const ECP2_PATH: &str = "/ecp-session";
/// Subprotocolo WebSocket.
pub const SUBPROTOCOL: &str = "ecp-2";
/// Constante pública usada no desafio/resposta (a mesma em todas as TVs; não é
/// um segredo por dispositivo). Publicada por vários projetos de código aberto
/// e artigos que documentam o protocolo (fontes em `docs/ecp2.md`).
pub const AUTH_KEY: &str = "F3A278B8-1C6F-44A9-9D89-F1979CA4C6F1";

/// Eventos assinados (`param-events`). Os que interessam ao status: energia,
/// player, app aberto/fechado, entrada da TV, protetor de tela e canal.
pub const EVENTS: &str = "+power-mode-changed,+media-player-state-changed,+plugin-ui-run,+plugin-ui-exit,+tvinput-ui-run,+tvinput-ui-exit,+screensaver-run,+screensaver-exit,+tv-channel-changed";

/// Únicas requisições que este módulo envia (todas só de leitura ou de sessão).
pub const ALLOWED_REQUESTS: &[&str] = &[
  "authenticate",
  "request-events",
  "query-device-info",
  "query-active-app",
  "query-media-player",
];

/// Evento com o status de um dispositivo vindo do ECP-2.
pub const DEVICE_STATUS_EVENT: &str = "device-status-changed";
/// Evento com a lista completa de [`RealtimeStatus`].
pub const REALTIME_STATUS_EVENT: &str = "realtime-status-changed";

/// Tempo máximo para conectar e para cada etapa da autenticação.
const STEP_TIMEOUT: Duration = Duration::from_secs(5);
/// Intervalo do ping WebSocket.
pub const HEARTBEAT_EVERY: Duration = Duration::from_secs(15);
/// Sem receber nada (nem pong) por este tempo: conexão considerada morta.
pub const SILENCE_TIMEOUT: Duration = Duration::from_secs(40);
/// Espera após um evento antes de reler app/player (agrupa rajadas de eventos).
const REFRESH_DEBOUNCE: Duration = Duration::from_millis(250);
/// Com que frequência o supervisor confere a lista de dispositivos conhecidos.
const RECONCILE_EVERY: Duration = Duration::from_secs(15);
/// Primeiro intervalo de reconexão e o teto do backoff.
const BACKOFF_BASE: Duration = Duration::from_secs(2);
const BACKOFF_MAX: Duration = Duration::from_secs(120);

// ---------------------------------------------------------------------------
// Configurações
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RealtimeSettings {
  /// Experimental; padrão: desligado.
  pub enabled: bool,
}

// ---------------------------------------------------------------------------
// Protocolo (funções puras, testáveis)
// ---------------------------------------------------------------------------

/// Resposta ao desafio: `base64(SHA1(desafio + AUTH_KEY))`, com o desafio
/// usado como texto (sem decodificar o base64).
pub fn auth_response(challenge: &str) -> String {
  let mut h = Sha1::new();
  h.update(challenge.as_bytes());
  h.update(AUTH_KEY.as_bytes());
  base64::engine::general_purpose::STANDARD.encode(h.finalize())
}

/// Monta uma requisição JSON. Recusa (em `debug`) e devolve `None` para
/// qualquer requisição fora de [`ALLOWED_REQUESTS`].
pub fn request_json(name: &str, id: u64, params: &[(&str, &str)]) -> Option<String> {
  if !ALLOWED_REQUESTS.contains(&name) {
    debug_assert!(false, "requisição ECP-2 não permitida: {name}");
    return None;
  }
  let mut obj = serde_json::Map::new();
  obj.insert("request".into(), Value::String(name.into()));
  obj.insert("request-id".into(), Value::String(id.to_string()));
  for (k, v) in params {
    obj.insert((*k).into(), Value::String((*v).into()));
  }
  Some(Value::Object(obj).to_string())
}

/// Mensagem recebida da TV.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Incoming {
  /// `{"notify":"authenticate","param-challenge":...}`
  Challenge(String),
  /// Resposta a uma requisição; `content` já decodificado do base64.
  Response {
    name: String,
    id: String,
    status: u16,
    content: Option<String>,
  },
  /// Evento assíncrono; `params` sem o prefixo `param-`.
  Notify {
    name: String,
    params: BTreeMap<String, String>,
  },
}

fn str_field(obj: &serde_json::Map<String, Value>, key: &str) -> Option<String> {
  match obj.get(key)? {
    Value::String(s) => Some(s.clone()),
    Value::Number(n) => Some(n.to_string()),
    Value::Bool(b) => Some(b.to_string()),
    _ => None,
  }
}

/// Decodifica `content-data` (base64 de um XML).
pub fn decode_content(b64: &str) -> Option<String> {
  let bytes = base64::engine::general_purpose::STANDARD
    .decode(b64.trim())
    .ok()?;
  String::from_utf8(bytes).ok()
}

/// Interpreta uma mensagem de texto da TV. `None` para JSON inválido ou formato
/// desconhecido.
pub fn parse_message(text: &str) -> Option<Incoming> {
  let Value::Object(obj) = serde_json::from_str::<Value>(text).ok()? else {
    return None;
  };
  if let Some(name) = str_field(&obj, "notify") {
    if name == "authenticate" {
      return str_field(&obj, "param-challenge").map(Incoming::Challenge);
    }
    let params = obj
      .iter()
      .filter_map(|(k, _)| {
        let short = k.strip_prefix("param-")?;
        Some((short.to_string(), str_field(&obj, k)?))
      })
      .collect();
    return Some(Incoming::Notify { name, params });
  }
  if obj.contains_key("response") || obj.contains_key("response-id") || obj.contains_key("status") {
    return Some(Incoming::Response {
      name: str_field(&obj, "response").unwrap_or_default(),
      id: str_field(&obj, "response-id").unwrap_or_default(),
      status: str_field(&obj, "status")
        .and_then(|s| s.parse().ok())
        .unwrap_or(0),
      content: str_field(&obj, "content-data").and_then(|c| decode_content(&c)),
    });
  }
  None
}

/// `power-on` → `PowerOn`, `display-off` → `DisplayOff` (o formato do
/// `device-info`, que é o que o frontend já conhece).
pub fn power_mode_from_event(v: &str) -> String {
  v.split(['-', '_'])
    .filter(|p| !p.is_empty())
    .map(|p| {
      let mut c = p.chars();
      match c.next() {
        Some(f) => f.to_ascii_uppercase().to_string() + &c.as_str().to_ascii_lowercase(),
        None => String::new(),
      }
    })
    .collect()
}

/// O que fazer com um evento.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotifyEffect {
  /// Energia mudou (valor já no formato do `device-info`); também relê app/player.
  Power(String),
  /// App, entrada, player ou canal mudou: reler app ativo e player.
  Refresh,
  /// Evento sem efeito no status.
  Ignore,
}

pub fn classify_notify(name: &str, params: &BTreeMap<String, String>) -> NotifyEffect {
  match name {
    "power-mode-changed" => match params.get("power-mode") {
      Some(p) if !p.trim().is_empty() => NotifyEffect::Power(power_mode_from_event(p.trim())),
      _ => NotifyEffect::Refresh,
    },
    "media-player-state-changed"
    | "plugin-ui-run"
    | "plugin-ui-exit"
    | "tvinput-ui-run"
    | "tvinput-ui-exit"
    | "tv-input-changed"
    | "screensaver-run"
    | "screensaver-exit"
    | "tv-channel-changed" => NotifyEffect::Refresh,
    _ => NotifyEffect::Ignore,
  }
}

/// Espera antes da tentativa de reconexão `attempt` (0 = primeira falha):
/// 2 s, 4 s, 8 s ... até [`BACKOFF_MAX`].
pub fn backoff_delay(attempt: u32) -> Duration {
  let factor = 1u32.checked_shl(attempt.min(16)).unwrap_or(u32::MAX);
  BACKOFF_BASE.saturating_mul(factor).min(BACKOFF_MAX)
}

/// Heartbeat: a conexão está morta se nada chegou há mais de [`SILENCE_TIMEOUT`].
pub fn is_silent(since_last_rx: Duration) -> bool {
  since_last_rx > SILENCE_TIMEOUT
}

/// Aplica a resposta de uma consulta ao status. Retorna `true` se mudou algo.
pub fn apply_response(status: &mut DeviceStatus, name: &str, content: &str) -> bool {
  let before = status.clone();
  match name {
    "query-active-app" => {
      if let Ok(app) = ecp::parse_active_app(content) {
        status.active_app = app;
      }
    }
    "query-media-player" => {
      if let Ok(player) = ecp::parse_media_player(content) {
        status.player = player;
      }
    }
    "query-device-info" => {
      if let Ok(d) = ecp::parse_device_info("", content)
        && !d.power_mode.is_empty()
      {
        status.power_mode = Some(d.power_mode);
      }
    }
    _ => {}
  }
  *status != before
}

// ---------------------------------------------------------------------------
// Estado das conexões
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ConnState {
  Connecting,
  /// Autenticado e assinando eventos.
  Connected,
  /// Sem conexão (aguardando nova tentativa): o frontend usa o polling normal.
  Fallback,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RealtimeStatus {
  pub serial: String,
  pub name: String,
  pub state: ConnState,
  /// Tentativas seguidas que falharam (0 quando conectado).
  pub failures: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceStatusEvent {
  pub serial: String,
  pub status: DeviceStatus,
}

struct Worker {
  ip: Ipv4Addr,
  stop: watch::Sender<bool>,
  task: JoinHandle<()>,
}

#[derive(Default)]
struct Inner {
  supervisor: Option<JoinHandle<()>>,
  workers: HashMap<String, Worker>,
  statuses: BTreeMap<String, RealtimeStatus>,
}

/// Estado gerenciado pelo Tauri.
#[derive(Default)]
pub struct RealtimeState(Mutex<Inner>);

impl RealtimeState {
  fn list(&self) -> Vec<RealtimeStatus> {
    self
      .0
      .lock()
      .map(|i| i.statuses.values().cloned().collect())
      .unwrap_or_default()
  }
}

fn emit_statuses(app: &AppHandle) {
  let list = app.state::<RealtimeState>().list();
  if let Err(e) = app.emit(REALTIME_STATUS_EVENT, &list) {
    log::warn!("falha ao emitir {REALTIME_STATUS_EVENT}: {e}");
  }
}

fn set_state(app: &AppHandle, serial: &str, state: ConnState, failures: u32) {
  let changed = {
    let rt = app.state::<RealtimeState>();
    let Ok(mut inner) = rt.0.lock() else { return };
    match inner.statuses.get_mut(serial) {
      Some(s) if s.state != state || s.failures != failures => {
        s.state = state;
        s.failures = failures;
        true
      }
      _ => false,
    }
  };
  if changed {
    emit_statuses(app);
  }
}

// ---------------------------------------------------------------------------
// Sessão (uma conexão)
// ---------------------------------------------------------------------------

type Ws =
  tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

/// Fim de uma sessão.
enum SessionEnd {
  /// Pedido de parada (opção desligada / IP mudou): não reconecta.
  Stopped,
  /// Caiu depois de autenticar (reconecta com o backoff zerado).
  Dropped(String),
  /// Falhou antes de autenticar (reconecta com backoff crescente).
  Failed(String),
}

struct Session {
  ws: Ws,
  next_id: u64,
}

impl Session {
  async fn send(&mut self, name: &str, params: &[(&str, &str)]) -> Result<(), String> {
    self.next_id += 1;
    let Some(json) = request_json(name, self.next_id, params) else {
      return Err(format!("requisição não permitida: {name}"));
    };
    self
      .ws
      .send(Message::text(json))
      .await
      .map_err(|e| e.to_string())
  }

  /// Próxima mensagem de texto interpretável, com prazo.
  async fn recv_until(&mut self, deadline: Instant) -> Result<Incoming, String> {
    loop {
      let msg = tokio::time::timeout_at(deadline, self.ws.next())
        .await
        .map_err(|_| "tempo esgotado".to_string())?;
      match msg {
        Some(Ok(Message::Text(t))) => {
          if let Some(m) = parse_message(t.as_str()) {
            return Ok(m);
          }
        }
        Some(Ok(Message::Close(_))) | None => return Err("conexão fechada".into()),
        Some(Ok(_)) => {}
        Some(Err(e)) => return Err(e.to_string()),
      }
    }
  }
}

async fn connect(ip: Ipv4Addr) -> Result<Session, String> {
  if crate::e2e::blocks(ip) {
    return Err("modo E2E: só loopback".into());
  }
  let url = format!("ws://{ip}:{}{ECP2_PATH}", crate::e2e::ecp_port(ip));
  let mut req = url.into_client_request().map_err(|e| e.to_string())?;
  req.headers_mut().insert(
    "Sec-WebSocket-Protocol",
    HeaderValue::from_static(SUBPROTOCOL),
  );
  let (ws, _) = tokio::time::timeout(STEP_TIMEOUT, tokio_tungstenite::connect_async(req))
    .await
    .map_err(|_| "tempo esgotado ao conectar".to_string())?
    .map_err(|e| e.to_string())?;
  let mut s = Session { ws, next_id: 0 };

  // Desafio → resposta → 200.
  let deadline = Instant::now() + STEP_TIMEOUT;
  let challenge = loop {
    if let Incoming::Challenge(c) = s.recv_until(deadline).await? {
      break c;
    }
  };
  let response = auth_response(&challenge);
  s.send("authenticate", &[("param-response", &response)])
    .await?;
  loop {
    if let Incoming::Response { name, status, .. } = s.recv_until(deadline).await?
      && name == "authenticate"
    {
      if status == 200 {
        break;
      }
      return Err(format!("autenticação recusada ({status})"));
    }
  }
  Ok(s)
}

async fn refresh(s: &mut Session) -> Result<(), String> {
  s.send("query-active-app", &[]).await?;
  s.send("query-media-player", &[]).await
}

fn emit_status(app: &AppHandle, serial: &str, status: &DeviceStatus) {
  let payload = DeviceStatusEvent {
    serial: serial.to_string(),
    status: status.clone(),
  };
  if let Err(e) = app.emit(DEVICE_STATUS_EVENT, &payload) {
    log::warn!("falha ao emitir {DEVICE_STATUS_EVENT}: {e}");
  }
}

async fn session(
  app: &AppHandle,
  serial: &str,
  ip: Ipv4Addr,
  stop: &mut watch::Receiver<bool>,
) -> SessionEnd {
  let mut s = tokio::select! {
    r = connect(ip) => match r {
      Ok(s) => s,
      Err(e) => return SessionEnd::Failed(e),
    },
    _ = stop.changed() => return SessionEnd::Stopped,
  };

  let setup = async {
    s.send("request-events", &[("param-events", EVENTS)])
      .await?;
    s.send("query-device-info", &[]).await?;
    refresh(&mut s).await
  };
  if let Err(e) = setup.await {
    return SessionEnd::Failed(e);
  }
  set_state(app, serial, ConnState::Connected, 0);
  log::info!("ECP-2: conectado a {serial}");

  let mut status = DeviceStatus {
    active_app: None,
    player: None,
    power_mode: None,
    limited: false,
  };
  // Só emite depois das primeiras respostas de app e player.
  let mut have_app = false;
  let mut have_player = false;
  let mut last_emitted: Option<DeviceStatus> = None;
  let mut last_rx = Instant::now();
  let mut refresh_at: Option<Instant> = None;
  let mut heartbeat = tokio::time::interval_at(Instant::now() + HEARTBEAT_EVERY, HEARTBEAT_EVERY);

  loop {
    let debounce_at = refresh_at;
    let debounce = async move {
      match debounce_at {
        Some(t) => tokio::time::sleep_until(t).await,
        None => std::future::pending().await,
      }
    };
    tokio::select! {
      _ = stop.changed() => {
        let _ = s.ws.close(None).await;
        break SessionEnd::Stopped;
      }
      _ = heartbeat.tick() => {
        if is_silent(last_rx.elapsed()) {
          break SessionEnd::Dropped("sem resposta (heartbeat)".into());
        }
        if let Err(e) = s.ws.send(Message::Ping(Default::default())).await {
          break SessionEnd::Dropped(e.to_string());
        }
      }
      _ = debounce => {
        refresh_at = None;
        if let Err(e) = refresh(&mut s).await {
          break SessionEnd::Dropped(e);
        }
      }
      msg = s.ws.next() => {
        last_rx = Instant::now();
        let text = match msg {
          Some(Ok(Message::Text(t))) => t,
          Some(Ok(Message::Close(_))) | None => break SessionEnd::Dropped("conexão fechada".into()),
          Some(Ok(_)) => continue,
          Some(Err(e)) => break SessionEnd::Dropped(e.to_string()),
        };
        match parse_message(text.as_str()) {
          Some(Incoming::Notify { name, params }) => {
            log::debug!("ECP-2 {serial}: evento {name}");
            match classify_notify(&name, &params) {
              NotifyEffect::Power(p) => {
                status.power_mode = Some(p);
                refresh_at.get_or_insert(Instant::now() + REFRESH_DEBOUNCE);
              }
              NotifyEffect::Refresh => {
                refresh_at.get_or_insert(Instant::now() + REFRESH_DEBOUNCE);
              }
              NotifyEffect::Ignore => continue,
            }
          }
          Some(Incoming::Response { name, status: code, content, .. }) => {
            // Uma consulta que falhou não muda o status, mas conta como respondida
            // (senão nada seria emitido numa TV que não responde a uma delas).
            have_app |= name == "query-active-app";
            have_player |= name == "query-media-player";
            if code == 200
              && let Some(xml) = content
            {
              apply_response(&mut status, &name, &xml);
            }
          }
          _ => continue,
        }
        if have_app && have_player && last_emitted.as_ref() != Some(&status) {
          emit_status(app, serial, &status);
          last_emitted = Some(status.clone());
        }
      }
    }
  }
}

async fn run_device(app: AppHandle, serial: String, ip: Ipv4Addr, mut stop: watch::Receiver<bool>) {
  let mut failures: u32 = 0;
  loop {
    set_state(&app, &serial, ConnState::Connecting, failures);
    match session(&app, &serial, ip, &mut stop).await {
      SessionEnd::Stopped => return,
      SessionEnd::Dropped(e) => {
        log::info!("ECP-2: conexão com {serial} caiu: {e}");
        failures = 0;
      }
      SessionEnd::Failed(e) => {
        log::debug!("ECP-2: falha ao conectar a {serial} ({ip}): {e}");
        failures = failures.saturating_add(1);
      }
    }
    set_state(&app, &serial, ConnState::Fallback, failures);
    let wait = backoff_delay(failures.saturating_sub(1));
    tokio::select! {
      _ = tokio::time::sleep(wait) => {}
      _ = stop.changed() => return,
    }
  }
}

// ---------------------------------------------------------------------------
// Supervisor
// ---------------------------------------------------------------------------

/// Dispositivos conhecidos com IP válido: (serial, nome, ip).
fn targets(app: &AppHandle) -> Vec<(String, String, Ipv4Addr)> {
  app
    .state::<KnownDevices>()
    .list(app)
    .unwrap_or_default()
    .into_iter()
    .filter_map(|d| {
      ecp::validate_ip(&d.last_ip)
        .ok()
        .map(|ip| (d.serial, d.name, ip))
    })
    .collect()
}

/// Abre/fecha conexões para refletir a lista de dispositivos conhecidos.
fn reconcile(app: &AppHandle) {
  let wanted = targets(app);
  let rt = app.state::<RealtimeState>();
  let changed = {
    let Ok(mut inner) = rt.0.lock() else { return };
    let mut changed = false;
    // Some ou mudou de IP: fecha.
    let stale: Vec<String> = inner
      .workers
      .iter()
      .filter(|(serial, w)| !wanted.iter().any(|(s, _, ip)| s == *serial && *ip == w.ip))
      .map(|(s, _)| s.clone())
      .collect();
    for serial in stale {
      if let Some(w) = inner.workers.remove(&serial) {
        let _ = w.stop.send(true);
      }
      inner.statuses.remove(&serial);
      changed = true;
    }
    for (serial, name, ip) in wanted {
      if let Some(s) = inner.statuses.get_mut(&serial)
        && s.name != name
      {
        s.name = name.clone();
        changed = true;
      }
      if inner.workers.contains_key(&serial) {
        continue;
      }
      let (tx, rx) = watch::channel(false);
      let task = tauri::async_runtime::spawn(run_device(app.clone(), serial.clone(), ip, rx));
      inner.statuses.insert(
        serial.clone(),
        RealtimeStatus {
          serial: serial.clone(),
          name,
          state: ConnState::Connecting,
          failures: 0,
        },
      );
      inner.workers.insert(serial, Worker { ip, stop: tx, task });
      changed = true;
    }
    // Tarefas que terminaram sozinhas (não deveria acontecer) são recriadas no próximo ciclo.
    inner.workers.retain(|_, w| !w.task.inner().is_finished());
    changed
  };
  if changed {
    emit_statuses(app);
  }
}

async fn supervise(app: AppHandle) {
  let mut interval = tokio::time::interval(RECONCILE_EVERY);
  interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
  loop {
    interval.tick().await;
    reconcile(&app);
  }
}

fn start(app: &AppHandle) {
  let rt = app.state::<RealtimeState>();
  let Ok(mut inner) = rt.0.lock() else { return };
  if inner.supervisor.is_none() {
    log::info!("ECP-2: tempo real ligado");
    inner.supervisor = Some(tauri::async_runtime::spawn(supervise(app.clone())));
  }
}

/// Para o supervisor e fecha todas as conexões (frame Close).
fn stop(app: &AppHandle) {
  let rt = app.state::<RealtimeState>();
  {
    let Ok(mut inner) = rt.0.lock() else { return };
    if let Some(task) = inner.supervisor.take() {
      task.abort();
      log::info!("ECP-2: tempo real desligado");
    }
    for (_, w) in inner.workers.drain() {
      let _ = w.stop.send(true);
    }
    inner.statuses.clear();
  }
  emit_statuses(app);
}

// ---------------------------------------------------------------------------
// Integração com o app
// ---------------------------------------------------------------------------

/// Registra o estado e conecta se a opção estiver ligada (chamado no `setup`).
pub fn init(app: &AppHandle) {
  app.manage(RealtimeState::default());
  if app.state::<SettingsState>().get().realtime.enabled {
    start(app);
  }
}

pub fn on_settings_changed(app: &AppHandle, old: &RealtimeSettings, new: &RealtimeSettings) {
  match (old.enabled, new.enabled) {
    (false, true) => start(app),
    (true, false) => stop(app),
    _ => {}
  }
}

/// Fecha as conexões ao sair do app.
pub fn shutdown(app: &AppHandle) {
  if app.try_state::<RealtimeState>().is_some() {
    stop(app);
  }
}

/// Estado das conexões (vazio com a opção desligada).
#[tauri::command]
pub fn get_realtime_status(state: State<'_, RealtimeState>) -> Vec<RealtimeStatus> {
  state.list()
}

#[cfg(test)]
mod tests {
  use super::*;

  // Mensagens reais capturadas de uma Roku TV (identificadores trocados por
  // valores fictícios; timestamps e desafios mantidos como formato).
  const CHALLENGE: &str = r#"{"notify":"authenticate","param-challenge":"AyCBTDxA6o3v+UjUSYRb1g==","param-methods":["client-id","jwt"],"timestamp":"512176.190"}"#;
  const AUTH_OK: &str =
    r#"{"response":"authenticate","response-id":"1","status":"200","status-msg":"OK"}"#;
  const EVENTS_ACCEPTED: &str =
    r#"{"response":"request-events","response-id":"2","status":"202","status-msg":"Accepted"}"#;
  const NOT_FOUND: &str =
    r#"{"response":"query-bogus","response-id":"6","status":"404","status-msg":"Not Found"}"#;
  const POWER_ON: &str =
    r#"{"notify":"power-mode-changed","param-power-mode":"power-on","timestamp":"843087.742"}"#;
  const DISPLAY_OFF: &str =
    r#"{"notify":"power-mode-changed","param-power-mode":"display-off","timestamp":"843094.468"}"#;

  const PLAYER_XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" ?>\n<player state=\"play\" error=\"false\">\n\t<plugin id=\"837\" name=\"YouTube\" />\n\t<format audio=\"opus\" video=\"av1\" captions=\"none\" drm=\"none\" />\n\t<position>1547095 ms</position>\n</player>\n";
  const ACTIVE_APP_XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" ?>\n<active-app>\n\t<app id=\"837\" type=\"appl\" subtype=\"ndka\" version=\"2.26.113\" ui-location=\"837\">YouTube</app>\n</active-app>\n";
  const DEVICE_INFO_XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" ?>\n<device-info>\n\t<serial-number>X00000TEST01</serial-number>\n\t<user-device-name>TV de Teste</user-device-name>\n\t<model-name>Roku TV</model-name>\n\t<is-tv>true</is-tv>\n\t<power-mode>PowerOn</power-mode>\n</device-info>\n";

  fn b64(s: &str) -> String {
    base64::engine::general_purpose::STANDARD.encode(s)
  }

  fn query_response(name: &str, id: u32, xml: &str) -> String {
    format!(
      r#"{{"content-data":"{}","content-type":"text/xml; charset=\"utf-8\"","response":"{name}","response-id":"{id}","status":"200","status-msg":"OK"}}"#,
      b64(xml)
    )
  }

  #[test]
  fn auth_response_matches_published_vector() {
    // Vetor publicado (juangom/roku_remote, docs/ECP2_PROTOCOL.md).
    assert_eq!(
      auth_response("AyCBTDxA6o3v+UjUSYRb1g=="),
      "SaCJPcD5cKOGN7LAbeht+IjxkXs="
    );
  }

  #[test]
  fn parses_challenge_and_responses() {
    assert_eq!(
      parse_message(CHALLENGE),
      Some(Incoming::Challenge("AyCBTDxA6o3v+UjUSYRb1g==".into()))
    );
    assert_eq!(
      parse_message(AUTH_OK),
      Some(Incoming::Response {
        name: "authenticate".into(),
        id: "1".into(),
        status: 200,
        content: None
      })
    );
    assert!(matches!(
      parse_message(EVENTS_ACCEPTED),
      Some(Incoming::Response { status: 202, .. })
    ));
    assert!(matches!(
      parse_message(NOT_FOUND),
      Some(Incoming::Response { status: 404, .. })
    ));
    let Some(Incoming::Response { name, content, .. }) =
      parse_message(&query_response("query-media-player", 3, PLAYER_XML))
    else {
      panic!("resposta esperada");
    };
    assert_eq!(name, "query-media-player");
    assert_eq!(content.as_deref(), Some(PLAYER_XML));
    // Lixo e formatos desconhecidos.
    assert_eq!(parse_message("not json"), None);
    assert_eq!(parse_message("[1,2]"), None);
    assert_eq!(parse_message(r#"{"hello":"x"}"#), None);
    // Desafio sem o parâmetro: inválido.
    assert_eq!(parse_message(r#"{"notify":"authenticate"}"#), None);
  }

  #[test]
  fn parses_notifications() {
    let Some(Incoming::Notify { name, params }) = parse_message(POWER_ON) else {
      panic!("evento esperado");
    };
    assert_eq!(name, "power-mode-changed");
    assert_eq!(
      params.get("power-mode").map(String::as_str),
      Some("power-on")
    );
    assert!(!params.contains_key("timestamp"));
    assert_eq!(
      classify_notify(&name, &params),
      NotifyEffect::Power("PowerOn".into())
    );
    let Some(Incoming::Notify { name, params }) = parse_message(DISPLAY_OFF) else {
      panic!("evento esperado");
    };
    assert_eq!(
      classify_notify(&name, &params),
      NotifyEffect::Power("DisplayOff".into())
    );
    let empty = BTreeMap::new();
    assert_eq!(
      classify_notify("plugin-ui-run", &empty),
      NotifyEffect::Refresh
    );
    assert_eq!(
      classify_notify("media-player-state-changed", &empty),
      NotifyEffect::Refresh
    );
    assert_eq!(
      classify_notify("power-mode-changed", &empty),
      NotifyEffect::Refresh
    );
    assert_eq!(
      classify_notify("volume-changed", &empty),
      NotifyEffect::Ignore
    );
  }

  #[test]
  fn power_mode_names() {
    assert_eq!(power_mode_from_event("power-on"), "PowerOn");
    assert_eq!(power_mode_from_event("display-off"), "DisplayOff");
    assert_eq!(power_mode_from_event("ready"), "Ready");
    assert_eq!(power_mode_from_event("Headless"), "Headless");
  }

  #[test]
  fn requests_are_serialized_and_restricted() {
    let json = request_json(
      "request-events",
      2,
      &[("param-events", "+power-mode-changed")],
    )
    .unwrap();
    let v: Value = serde_json::from_str(&json).unwrap();
    assert_eq!(v["request"], "request-events");
    assert_eq!(v["request-id"], "2");
    assert_eq!(v["param-events"], "+power-mode-changed");
    let auth = request_json("authenticate", 1, &[("param-response", "abc=")]).unwrap();
    assert!(auth.contains(r#""param-response":"abc=""#));
    // Comandos (teclas, launch, energia) nunca estão na lista permitida.
    for forbidden in [
      "key-press",
      "key-down",
      "key-up",
      "launch",
      "input",
      "power",
    ] {
      assert!(!ALLOWED_REQUESTS.contains(&forbidden), "{forbidden}");
    }
    // Todos os eventos assinados têm o formato "+nome".
    assert!(EVENTS.split(',').all(|e| e.starts_with('+') && e.len() > 1));
  }

  #[test]
  #[cfg(not(debug_assertions))]
  fn forbidden_request_is_refused() {
    assert_eq!(request_json("key-press", 1, &[("param-key", "Home")]), None);
  }

  #[test]
  #[cfg(debug_assertions)]
  #[should_panic(expected = "não permitida")]
  fn forbidden_request_panics_in_debug() {
    let _ = request_json("key-press", 1, &[("param-key", "Home")]);
  }

  #[test]
  fn responses_update_status() {
    let mut st = DeviceStatus {
      active_app: None,
      player: None,
      power_mode: None,
      limited: false,
    };
    let get = |json: &str| match parse_message(json) {
      Some(Incoming::Response { name, content, .. }) => (name, content.unwrap()),
      other => panic!("{other:?}"),
    };
    let (n, c) = get(&query_response("query-active-app", 4, ACTIVE_APP_XML));
    assert!(apply_response(&mut st, &n, &c));
    assert_eq!(st.active_app.as_ref().unwrap().id, "837");
    let (n, c) = get(&query_response("query-media-player", 3, PLAYER_XML));
    assert!(apply_response(&mut st, &n, &c));
    let p = st.player.as_ref().unwrap();
    assert_eq!(p.state, "play");
    assert_eq!(p.position_ms, Some(1_547_095));
    // Mesma resposta: nada muda.
    assert!(!apply_response(&mut st, &n, &c));
    let (n, c) = get(&query_response("query-device-info", 5, DEVICE_INFO_XML));
    assert!(apply_response(&mut st, &n, &c));
    assert_eq!(st.power_mode.as_deref(), Some("PowerOn"));
    // XML inválido não apaga o que já se sabia.
    assert!(!apply_response(&mut st, "query-active-app", "<oops"));
    assert!(st.active_app.is_some());
  }

  #[test]
  fn backoff_schedule() {
    let secs: Vec<u64> = (0..9).map(|a| backoff_delay(a).as_secs()).collect();
    assert_eq!(secs, vec![2, 4, 8, 16, 32, 64, 120, 120, 120]);
    assert_eq!(backoff_delay(u32::MAX), BACKOFF_MAX);
  }

  #[test]
  fn heartbeat_timeout() {
    assert!(!is_silent(Duration::from_secs(0)));
    assert!(!is_silent(SILENCE_TIMEOUT));
    assert!(is_silent(SILENCE_TIMEOUT + Duration::from_millis(1)));
    // Pelo menos dois pings cabem antes de declarar a conexão morta.
    assert!(SILENCE_TIMEOUT >= HEARTBEAT_EVERY * 2);
  }

  #[test]
  fn settings_default_off() {
    assert!(!RealtimeSettings::default().enabled);
    let s: RealtimeSettings = serde_json::from_str("{}").unwrap();
    assert!(!s.enabled);
  }

  /// Teste manual contra uma TV real (só leitura): autentica, assina eventos e
  /// imprime o que chegar por `ROKUDECK_ECP2_SECS` segundos (padrão 20).
  /// `ROKUDECK_ECP2_IP=192.168.x.y cargo test ecp2::tests::live -- --ignored --nocapture`
  #[tokio::test]
  #[ignore]
  async fn live() {
    let Ok(ip) = std::env::var("ROKUDECK_ECP2_IP") else {
      return;
    };
    let secs: u64 = std::env::var("ROKUDECK_ECP2_SECS")
      .ok()
      .and_then(|s| s.parse().ok())
      .unwrap_or(20);
    let ip: Ipv4Addr = ip.parse().unwrap();
    let mut s = connect(ip).await.expect("conectar/autenticar");
    println!("autenticado");
    s.send("request-events", &[("param-events", EVENTS)])
      .await
      .unwrap();
    refresh(&mut s).await.unwrap();
    s.ws.send(Message::Ping(Default::default())).await.unwrap();
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end {
      match tokio::time::timeout_at(end, s.ws.next()).await {
        Ok(Some(Ok(Message::Text(t)))) => match parse_message(t.as_str()) {
          Some(Incoming::Response {
            name,
            status,
            content,
            ..
          }) => println!(
            "resposta {name} {status} ({} bytes)",
            content.map_or(0, |c| c.len())
          ),
          Some(Incoming::Notify { name, params }) => println!("evento {name} {params:?}"),
          other => println!("{other:?}"),
        },
        Ok(Some(Ok(Message::Pong(_)))) => println!("pong"),
        Ok(Some(Ok(m))) => println!("frame {m:?}"),
        Ok(Some(Err(e))) => panic!("{e}"),
        Ok(None) => break,
        Err(_) => break,
      }
    }
    let _ = s.ws.close(None).await;
  }
}
