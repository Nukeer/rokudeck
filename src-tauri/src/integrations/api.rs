//! API HTTP local (axum, no runtime tokio do app). Contrato em `docs/api.md`.
//!
//! Segurança:
//! - `Authorization: Bearer <token>` em **todas** as rotas (inclusive
//!   `health` e rotas inexistentes), comparado em tempo constante.
//! - Falhas de autenticação limitadas por IP ([`AuthLimiter`]): depois de
//!   [`MAX_AUTH_FAILURES`] em [`AUTH_WINDOW`], o IP recebe 429 até a janela passar.
//! - Pedidos com cabeçalho `Origin` (vindos de páginas no navegador) são
//!   recusados com 403 e não há CORS: um site aberto no navegador não
//!   consegue usar a API, nem por DNS rebinding.
//! - Corpo limitado a [`MAX_BODY_BYTES`]; JSON com campos desconhecidos é recusado.
//! - Por padrão só escuta em `127.0.0.1`; `bindLan` abre em `0.0.0.0`.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::extract::rejection::JsonRejection;
use axum::extract::{ConnectInfo, DefaultBodyLimit, Path, Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;
use tauri::{AppHandle, Manager};
use tokio::net::TcpListener;
use tokio::sync::watch;

use super::control::{self, AppControl, Command, DeviceControl};
use super::{
  LocalApiSettings, Service, ServiceStatus, config_changed, constant_time_eq, set_status,
};
use crate::i18n::{Lang, Msg};
use crate::settings::SettingsState;

pub const MAX_BODY_BYTES: usize = 4 * 1024;
pub const MAX_AUTH_FAILURES: u32 = 10;
pub const AUTH_WINDOW: Duration = Duration::from_secs(60);
/// Porta ocupada: tenta abrir de novo a cada...
const RETRY_BIND: Duration = Duration::from_secs(30);

// ---------------------------------------------------------------------------
// Limite de falhas de autenticação
// ---------------------------------------------------------------------------

/// Conta falhas de autenticação por IP numa janela fixa.
#[derive(Default)]
pub struct AuthLimiter(Mutex<HashMap<IpAddr, (Instant, u32)>>);

impl AuthLimiter {
  pub fn blocked_at(&self, ip: IpAddr, now: Instant) -> bool {
    let Ok(map) = self.0.lock() else {
      return true;
    };
    map
      .get(&ip)
      .is_some_and(|(start, n)| now.duration_since(*start) < AUTH_WINDOW && *n >= MAX_AUTH_FAILURES)
  }

  pub fn fail_at(&self, ip: IpAddr, now: Instant) {
    let Ok(mut map) = self.0.lock() else {
      return;
    };
    if map.len() > 1024 {
      map.retain(|_, (start, _)| now.duration_since(*start) < AUTH_WINDOW);
    }
    let entry = map.entry(ip).or_insert((now, 0));
    if now.duration_since(entry.0) >= AUTH_WINDOW {
      *entry = (now, 0);
    }
    entry.1 = entry.1.saturating_add(1);
  }
}

// ---------------------------------------------------------------------------
// Erros
// ---------------------------------------------------------------------------

/// Resposta de erro: `{ "error": "<código>", "message": "<texto em inglês>" }`.
#[derive(Debug)]
pub struct ApiError {
  pub status: StatusCode,
  pub code: &'static str,
  pub message: String,
}

impl ApiError {
  fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
    Self {
      status,
      code,
      message: message.into(),
    }
  }
}

impl From<Msg> for ApiError {
  fn from(m: Msg) -> Self {
    let (status, code) = match &m {
      Msg::UnknownDevice(_) => (StatusCode::NOT_FOUND, "unknown_device"),
      Msg::MacroNotFound(_) => (StatusCode::NOT_FOUND, "unknown_macro"),
      Msg::UnknownKey(_)
      | Msg::InvalidAppId(_)
      | Msg::MacroInvalidId(_)
      | Msg::MqttInvalidCommand(_) => (StatusCode::BAD_REQUEST, "invalid_request"),
      Msg::MacrosDisabled => (StatusCode::CONFLICT, "macros_disabled"),
      Msg::MacroAlreadyRunning(_) => (StatusCode::CONFLICT, "macro_running"),
      Msg::NoKnownMac(_) | Msg::WolSendFailed => (StatusCode::CONFLICT, "cannot_wake"),
      Msg::TvUnreachable => (StatusCode::BAD_GATEWAY, "tv_unreachable"),
      Msg::TvForbidden => (StatusCode::BAD_GATEWAY, "tv_forbidden"),
      Msg::TvHttpStatus(_) | Msg::TvInvalidResponse(_) => (StatusCode::BAD_GATEWAY, "tv_error"),
      _ => (StatusCode::INTERNAL_SERVER_ERROR, "internal"),
    };
    // Inglês fixo: clientes de automação precisam de mensagens estáveis.
    Self::new(status, code, m.tr(Lang::En))
  }
}

impl From<JsonRejection> for ApiError {
  fn from(r: JsonRejection) -> Self {
    let status = if r.status() == StatusCode::PAYLOAD_TOO_LARGE {
      StatusCode::PAYLOAD_TOO_LARGE
    } else {
      StatusCode::BAD_REQUEST
    };
    Self::new(status, "invalid_body", r.body_text())
  }
}

impl IntoResponse for ApiError {
  fn into_response(self) -> Response {
    let mut resp = (
      self.status,
      Json(json!({ "error": self.code, "message": self.message })),
    )
      .into_response();
    if self.status == StatusCode::UNAUTHORIZED {
      resp
        .headers_mut()
        .insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
    }
    resp
  }
}

type ApiResult<T> = Result<Json<T>, ApiError>;

// ---------------------------------------------------------------------------
// Rotas
// ---------------------------------------------------------------------------

pub struct ApiState<C> {
  pub control: C,
  pub token: String,
  pub limiter: AuthLimiter,
}

impl<C> ApiState<C> {
  pub fn new(control: C, token: String) -> Self {
    Self {
      control,
      token,
      limiter: AuthLimiter::default(),
    }
  }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct KeyBody {
  key: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LaunchBody {
  app_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PowerBody {
  state: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MacroBody {
  macro_id: String,
}

/// Monta o roteador (público para os testes com um dispositivo falso).
pub fn router<C: DeviceControl>(state: Arc<ApiState<C>>) -> Router {
  Router::new()
    .route("/api/v1/health", get(health))
    .route("/api/v1/devices", get(devices::<C>))
    .route("/api/v1/devices/{serial}/status", get(status::<C>))
    .route("/api/v1/devices/{serial}/keypress", post(keypress::<C>))
    .route("/api/v1/devices/{serial}/launch", post(launch::<C>))
    .route("/api/v1/devices/{serial}/power", post(power::<C>))
    .route("/api/v1/devices/{serial}/macro", post(run_macro::<C>))
    .fallback(not_found)
    .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
    .layer(middleware::from_fn_with_state(state.clone(), auth::<C>))
    .with_state(state)
}

async fn auth<C: DeviceControl>(
  State(state): State<Arc<ApiState<C>>>,
  req: Request,
  next: Next,
) -> Response {
  if req.headers().contains_key(header::ORIGIN) {
    return ApiError::new(
      StatusCode::FORBIDDEN,
      "forbidden",
      "Browser requests are not allowed",
    )
    .into_response();
  }
  let ip = req
    .extensions()
    .get::<ConnectInfo<SocketAddr>>()
    .map(|c| c.0.ip())
    .unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED));
  let now = Instant::now();
  if state.limiter.blocked_at(ip, now) {
    return ApiError::new(
      StatusCode::TOO_MANY_REQUESTS,
      "too_many_attempts",
      "Too many failed authentication attempts; try again later",
    )
    .into_response();
  }
  let provided = req
    .headers()
    .get(header::AUTHORIZATION)
    .and_then(|v| v.to_str().ok())
    .and_then(|v| v.strip_prefix("Bearer "))
    .map(str::trim)
    .unwrap_or("");
  if state.token.is_empty() || !constant_time_eq(provided.as_bytes(), state.token.as_bytes()) {
    state.limiter.fail_at(ip, now);
    log::warn!("API local: autenticação recusada de {ip}");
    return ApiError::new(
      StatusCode::UNAUTHORIZED,
      "unauthorized",
      "Missing or invalid bearer token",
    )
    .into_response();
  }
  next.run(req).await
}

async fn not_found() -> ApiError {
  ApiError::new(StatusCode::NOT_FOUND, "not_found", "Route not found")
}

async fn health() -> Json<serde_json::Value> {
  Json(json!({ "ok": true, "version": env!("CARGO_PKG_VERSION") }))
}

fn check_serial(serial: &str) -> Result<(), ApiError> {
  if control::valid_serial(serial) {
    Ok(())
  } else {
    Err(Msg::UnknownDevice(serial.chars().take(64).collect()).into())
  }
}

async fn devices<C: DeviceControl>(
  State(s): State<Arc<ApiState<C>>>,
) -> ApiResult<Vec<control::ApiDevice>> {
  Ok(Json(s.control.devices().await?))
}

async fn status<C: DeviceControl>(
  State(s): State<Arc<ApiState<C>>>,
  Path(serial): Path<String>,
) -> ApiResult<control::TvState> {
  check_serial(&serial)?;
  Ok(Json(s.control.state(&serial).await?))
}

async fn run_command<C: DeviceControl>(
  s: &ApiState<C>,
  serial: &str,
  kind: &str,
  value: &str,
) -> ApiResult<serde_json::Value> {
  check_serial(serial)?;
  let cmd = Command::parse(kind, value)?;
  control::execute(&s.control, serial, &cmd).await?;
  Ok(Json(json!({ "ok": true })))
}

async fn keypress<C: DeviceControl>(
  State(s): State<Arc<ApiState<C>>>,
  Path(serial): Path<String>,
  body: Result<Json<KeyBody>, JsonRejection>,
) -> ApiResult<serde_json::Value> {
  let Json(b) = body?;
  run_command(&s, &serial, "key", &b.key).await
}

async fn launch<C: DeviceControl>(
  State(s): State<Arc<ApiState<C>>>,
  Path(serial): Path<String>,
  body: Result<Json<LaunchBody>, JsonRejection>,
) -> ApiResult<serde_json::Value> {
  let Json(b) = body?;
  run_command(&s, &serial, "launch", &b.app_id).await
}

async fn power<C: DeviceControl>(
  State(s): State<Arc<ApiState<C>>>,
  Path(serial): Path<String>,
  body: Result<Json<PowerBody>, JsonRejection>,
) -> ApiResult<serde_json::Value> {
  let Json(b) = body?;
  run_command(&s, &serial, "power", &b.state).await
}

async fn run_macro<C: DeviceControl>(
  State(s): State<Arc<ApiState<C>>>,
  Path(serial): Path<String>,
  body: Result<Json<MacroBody>, JsonRejection>,
) -> ApiResult<serde_json::Value> {
  let Json(b) = body?;
  run_command(&s, &serial, "macro", &b.macro_id).await
}

// ---------------------------------------------------------------------------
// Servidor
// ---------------------------------------------------------------------------

/// Endereço em que o servidor escuta.
pub fn bind_addr(cfg: &LocalApiSettings) -> SocketAddr {
  let ip = if cfg.bind_lan {
    Ipv4Addr::UNSPECIFIED
  } else {
    Ipv4Addr::LOCALHOST
  };
  SocketAddr::from((ip, cfg.port))
}

/// Erro ao abrir a porta, como [`Msg`].
pub fn bind_error(port: u16, e: &std::io::Error) -> Msg {
  match e.kind() {
    std::io::ErrorKind::AddrInUse | std::io::ErrorKind::PermissionDenied => {
      Msg::IntegrationPortInUse(port)
    }
    _ => Msg::IntegrationBindFailed(e.to_string()),
  }
}

/// Serve `router` em `listener` até `shutdown` terminar.
pub async fn serve(
  listener: TcpListener,
  router: Router,
  shutdown: impl std::future::Future<Output = ()> + Send + 'static,
) -> std::io::Result<()> {
  axum::serve(
    listener,
    router.into_make_service_with_connect_info::<SocketAddr>(),
  )
  .with_graceful_shutdown(shutdown)
  .await
}

/// Supervisor: sobe, derruba e reinicia o servidor conforme a configuração.
pub async fn supervise(app: AppHandle, mut rx: watch::Receiver<LocalApiSettings>) {
  loop {
    let cfg = rx.borrow_and_update().clone();
    if !cfg.active() {
      set_status(&app, Service::LocalApi, ServiceStatus::off());
      if config_changed(&mut rx, &cfg).await.is_err() {
        return;
      }
      continue;
    }
    let addr = bind_addr(&cfg);
    set_status(
      &app,
      Service::LocalApi,
      ServiceStatus::starting(addr.to_string()),
    );
    let listener = match TcpListener::bind(addr).await {
      Ok(l) => l,
      Err(e) => {
        let msg = bind_error(cfg.port, &e);
        log::warn!("API local: falha ao abrir {addr}: {e}");
        let lang = app.state::<SettingsState>().lang();
        set_status(
          &app,
          Service::LocalApi,
          ServiceStatus::error(addr.to_string(), msg.tr(lang)),
        );
        // Tenta de novo de tempos em tempos (a porta pode ser liberada).
        tokio::select! {
          r = config_changed(&mut rx, &cfg) => if r.is_err() { return },
          _ = tokio::time::sleep(RETRY_BIND) => {}
        }
        continue;
      }
    };
    log::info!(
      "API local no ar em {addr}{}",
      if cfg.bind_lan { " (rede local)" } else { "" }
    );
    set_status(
      &app,
      Service::LocalApi,
      ServiceStatus::running(addr.to_string()),
    );
    let state = Arc::new(ApiState::new(
      AppControl { app: app.clone() },
      cfg.token.clone(),
    ));
    let (stop_tx, stop_rx) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(serve(listener, router(state), async move {
      let _ = stop_rx.await;
    }));
    tokio::pin!(server);
    let closed = tokio::select! {
      r = config_changed(&mut rx, &cfg) => r.is_err(),
      r = &mut server => {
        // Terminou sozinho: erro de E/S.
        let err = match r {
          Ok(Ok(())) => "stopped".to_string(),
          Ok(Err(e)) => e.to_string(),
          Err(e) => e.to_string(),
        };
        log::warn!("API local parou: {err}");
        let lang = app.state::<SettingsState>().lang();
        set_status(
          &app,
          Service::LocalApi,
          ServiceStatus::error(addr.to_string(), Msg::IntegrationBindFailed(err).tr(lang)),
        );
        tokio::select! {
          r = config_changed(&mut rx, &cfg) => if r.is_err() { return },
          _ = tokio::time::sleep(RETRY_BIND) => {}
        }
        continue;
      }
    };
    let _ = stop_tx.send(());
    // Conexões em andamento têm alguns segundos para terminar.
    if tokio::time::timeout(Duration::from_secs(3), &mut server)
      .await
      .is_err()
    {
      server.abort();
    }
    log::info!("API local encerrada em {addr}");
    if closed {
      return;
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::integrations::control::{ApiDevice, TvState};
  use std::sync::Mutex as StdMutex;

  const TOKEN: &str = "test-token-0123456789abcdefghijklmnopqrstu";

  /// Dispositivo falso: um serial conhecido ("S1"), registra as chamadas.
  #[derive(Default)]
  struct Fake {
    calls: StdMutex<Vec<String>>,
  }

  impl Fake {
    fn known(&self, serial: &str) -> Result<(), Msg> {
      if serial == "S1" {
        Ok(())
      } else {
        Err(Msg::UnknownDevice(serial.into()))
      }
    }
    fn log(&self, s: String) {
      self.calls.lock().unwrap().push(s);
    }
  }

  impl DeviceControl for Fake {
    async fn devices(&self) -> Result<Vec<ApiDevice>, Msg> {
      Ok(vec![ApiDevice {
        serial: "S1".into(),
        display_name: "Sala".into(),
        name: "TV".into(),
        model: "M".into(),
        is_tv: true,
        ip: "10.0.0.5".into(),
        online: true,
      }])
    }
    async fn state(&self, serial: &str) -> Result<TvState, Msg> {
      self.known(serial)?;
      Ok(TvState::offline(serial))
    }
    async fn keypress(&self, serial: &str, key: &'static str) -> Result<(), Msg> {
      self.known(serial)?;
      self.log(format!("key {key}"));
      Ok(())
    }
    async fn launch(&self, serial: &str, app_id: &str) -> Result<(), Msg> {
      self.known(serial)?;
      self.log(format!("launch {app_id}"));
      Ok(())
    }
    async fn power(&self, serial: &str, on: bool) -> Result<(), Msg> {
      self.known(serial)?;
      self.log(format!("power {on}"));
      Ok(())
    }
    async fn run_macro(&self, serial: &str, macro_id: &str) -> Result<(), Msg> {
      self.known(serial)?;
      if macro_id == "busy" {
        return Err(Msg::MacroAlreadyRunning("TV".into()));
      }
      self.log(format!("macro {macro_id}"));
      Ok(())
    }
  }

  /// Sobe o servidor numa porta efêmera de 127.0.0.1.
  async fn start() -> (
    String,
    Arc<ApiState<Fake>>,
    tokio::sync::oneshot::Sender<()>,
  ) {
    let state = Arc::new(ApiState::new(Fake::default(), TOKEN.into()));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let (tx, rx) = tokio::sync::oneshot::channel::<()>();
    tokio::spawn(serve(listener, router(state.clone()), async move {
      let _ = rx.await;
    }));
    (base, state, tx)
  }

  fn client() -> reqwest::Client {
    reqwest::Client::builder().no_proxy().build().unwrap()
  }

  async fn get(base: &str, path: &str, token: Option<&str>) -> (u16, serde_json::Value) {
    let mut req = client().get(format!("{base}{path}"));
    if let Some(t) = token {
      req = req.bearer_auth(t);
    }
    let resp = req.send().await.unwrap();
    let status = resp.status().as_u16();
    (
      status,
      serde_json::from_str(&resp.text().await.unwrap()).unwrap_or(serde_json::Value::Null),
    )
  }

  async fn post(base: &str, path: &str, body: serde_json::Value) -> (u16, serde_json::Value) {
    let resp = client()
      .post(format!("{base}{path}"))
      .bearer_auth(TOKEN)
      .header("content-type", "application/json")
      .body(body.to_string())
      .send()
      .await
      .unwrap();
    let status = resp.status().as_u16();
    (
      status,
      serde_json::from_str(&resp.text().await.unwrap()).unwrap_or(serde_json::Value::Null),
    )
  }

  #[tokio::test]
  async fn auth_is_required_everywhere() {
    let (base, _state, _stop) = start().await;
    for path in ["/api/v1/health", "/api/v1/devices", "/nope"] {
      let (s, body) = get(&base, path, None).await;
      assert_eq!(s, 401, "{path} sem token");
      assert_eq!(body["error"], json!("unauthorized"));
      let (s, _) = get(&base, path, Some("wrong-token")).await;
      assert_eq!(s, 401, "{path} token errado");
    }
    let resp = client()
      .get(format!("{base}/api/v1/health"))
      .send()
      .await
      .unwrap();
    assert_eq!(
      resp.headers().get("www-authenticate").unwrap(),
      &HeaderValue::from_static("Bearer")
    );
    // Token certo, mas sem "Bearer ".
    let resp = client()
      .get(format!("{base}/api/v1/health"))
      .header("authorization", TOKEN)
      .send()
      .await
      .unwrap();
    assert_eq!(resp.status().as_u16(), 401);

    let (s, body) = get(&base, "/api/v1/health", Some(TOKEN)).await;
    assert_eq!(s, 200);
    assert_eq!(body["ok"], json!(true));
    let (s, body) = get(&base, "/nope", Some(TOKEN)).await;
    assert_eq!((s, body["error"].clone()), (404, json!("not_found")));
  }

  #[tokio::test]
  async fn browser_requests_are_refused() {
    let (base, _state, _stop) = start().await;
    let resp = client()
      .get(format!("{base}/api/v1/health"))
      .bearer_auth(TOKEN)
      .header("origin", "http://evil.example")
      .send()
      .await
      .unwrap();
    assert_eq!(resp.status().as_u16(), 403);
    assert!(resp.headers().get("access-control-allow-origin").is_none());
  }

  #[tokio::test]
  async fn failed_auth_is_rate_limited() {
    let (base, _state, _stop) = start().await;
    for _ in 0..MAX_AUTH_FAILURES {
      assert_eq!(get(&base, "/api/v1/health", Some("bad")).await.0, 401);
    }
    // Bloqueado: nem o token certo passa até a janela acabar.
    assert_eq!(get(&base, "/api/v1/health", Some(TOKEN)).await.0, 429);
  }

  #[test]
  fn limiter_window() {
    let l = AuthLimiter::default();
    let ip: IpAddr = "10.0.0.9".parse().unwrap();
    let t0 = Instant::now();
    for _ in 0..MAX_AUTH_FAILURES - 1 {
      l.fail_at(ip, t0);
    }
    assert!(!l.blocked_at(ip, t0));
    l.fail_at(ip, t0);
    assert!(l.blocked_at(ip, t0));
    assert!(!l.blocked_at("10.0.0.10".parse().unwrap(), t0));
    assert!(!l.blocked_at(ip, t0 + AUTH_WINDOW));
    l.fail_at(ip, t0 + AUTH_WINDOW);
    assert!(!l.blocked_at(ip, t0 + AUTH_WINDOW));
  }

  #[tokio::test]
  async fn routes_and_validation() {
    let (base, state, _stop) = start().await;
    let (s, body) = get(&base, "/api/v1/devices", Some(TOKEN)).await;
    assert_eq!(s, 200);
    assert_eq!(body[0]["serial"], json!("S1"));
    assert_eq!(body[0]["displayName"], json!("Sala"));
    assert_eq!(body[0]["online"], json!(true));

    let (s, body) = get(&base, "/api/v1/devices/S1/status", Some(TOKEN)).await;
    assert_eq!(s, 200);
    assert_eq!(body["power"], json!("off"));
    let (s, body) = get(&base, "/api/v1/devices/ZZ/status", Some(TOKEN)).await;
    assert_eq!((s, body["error"].clone()), (404, json!("unknown_device")));

    let p = "/api/v1/devices/S1";
    assert_eq!(
      post(&base, &format!("{p}/keypress"), json!({ "key": "Home" }))
        .await
        .0,
      200
    );
    let (s, body) = post(&base, &format!("{p}/keypress"), json!({ "key": "Reboot" })).await;
    assert_eq!((s, body["error"].clone()), (400, json!("invalid_request")));
    assert_eq!(
      post(
        &base,
        "/api/v1/devices/ZZ/keypress",
        json!({ "key": "Home" })
      )
      .await
      .0,
      404
    );
    assert_eq!(
      post(&base, &format!("{p}/launch"), json!({ "appId": "12" }))
        .await
        .0,
      200
    );
    assert_eq!(
      post(&base, &format!("{p}/launch"), json!({ "appId": "../x" }))
        .await
        .0,
      400
    );
    assert_eq!(
      post(&base, &format!("{p}/power"), json!({ "state": "on" }))
        .await
        .0,
      200
    );
    assert_eq!(
      post(&base, &format!("{p}/power"), json!({ "state": "maybe" }))
        .await
        .0,
      400
    );
    assert_eq!(
      post(&base, &format!("{p}/macro"), json!({ "macroId": "m1" }))
        .await
        .0,
      200
    );
    let (s, body) = post(&base, &format!("{p}/macro"), json!({ "macroId": "busy" })).await;
    assert_eq!((s, body["error"].clone()), (409, json!("macro_running")));

    // Corpo: campo errado, JSON quebrado, grande demais.
    let (s, body) = post(&base, &format!("{p}/keypress"), json!({ "k": "Home" })).await;
    assert_eq!((s, body["error"].clone()), (400, json!("invalid_body")));
    let resp = client()
      .post(format!("{base}{p}/keypress"))
      .bearer_auth(TOKEN)
      .header("content-type", "application/json")
      .body("{not json")
      .send()
      .await
      .unwrap();
    assert_eq!(resp.status().as_u16(), 400);
    let big = json!({ "key": "x".repeat(MAX_BODY_BYTES * 2) });
    assert_eq!(post(&base, &format!("{p}/keypress"), big).await.0, 413);

    assert_eq!(
      *state.control.calls.lock().unwrap(),
      vec!["key Home", "launch 12", "power true", "macro m1"]
    );
  }

  #[tokio::test]
  async fn bind_error_maps_port_in_use() {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    let e = TcpListener::bind(("127.0.0.1", port)).await.unwrap_err();
    assert_eq!(bind_error(port, &e), Msg::IntegrationPortInUse(port));
  }

  #[test]
  fn bind_address() {
    let mut cfg = LocalApiSettings::default();
    assert_eq!(bind_addr(&cfg).to_string(), "127.0.0.1:8765");
    cfg.bind_lan = true;
    assert_eq!(bind_addr(&cfg).to_string(), "0.0.0.0:8765");
  }
}
