//! Ganchos de teste de ponta a ponta (issue #19), controlados por variáveis de
//! ambiente. **Inertes quando as variáveis não existem** (uso normal do app).
//!
//! - `ROKUDECK_E2E_DEVICES="127.0.0.1:18060[,127.0.0.2:18061...]"`: troca a
//!   descoberta na LAN (SSDP + varredura da porta 8060) por esta lista fixa de
//!   servidores ECP falsos. Só endereços de **loopback** (127.0.0.0/8) são
//!   aceitos; entradas inválidas são ignoradas. Enquanto o modo E2E está ativo,
//!   o app também se recusa a falar ECP com qualquer IP que não seja loopback,
//!   então um teste nunca alcança uma TV de verdade na rede.
//! - `ROKUDECK_E2E_DATA_DIR="C:\\temp\\rokudeck-e2e"`: pasta usada no lugar de
//!   `app_data_dir` (settings.json, known_devices.json, histórico...) e do log,
//!   para os testes não tocarem nos dados reais do usuário.
//!
//! Usado por `e2e/` (ver `e2e/README.md`).

use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddrV4};
use std::path::PathBuf;
use std::sync::OnceLock;

use crate::ecp::ECP_PORT;

pub const DEVICES_VAR: &str = "ROKUDECK_E2E_DEVICES";
pub const DATA_DIR_VAR: &str = "ROKUDECK_E2E_DATA_DIR";

/// Interpreta `ROKUDECK_E2E_DEVICES`: `ip:porta` separados por vírgula (porta
/// opcional, padrão 8060). Só loopback; repetições do mesmo IP ficam com a primeira.
pub fn parse_devices(raw: &str) -> Vec<SocketAddrV4> {
  let mut out: Vec<SocketAddrV4> = Vec::new();
  for item in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
    let addr = match item.parse::<SocketAddrV4>() {
      Ok(a) => Some(a),
      Err(_) => item
        .parse::<Ipv4Addr>()
        .ok()
        .map(|ip| SocketAddrV4::new(ip, ECP_PORT)),
    };
    match addr {
      Some(a) if a.ip().is_loopback() && a.port() != 0 => {
        if !out.iter().any(|o| o.ip() == a.ip()) {
          out.push(a);
        }
      }
      _ => log::warn!("{DEVICES_VAR}: entrada ignorada: {item:?} (só loopback ip[:porta])"),
    }
  }
  out
}

fn devices_map() -> &'static HashMap<Ipv4Addr, u16> {
  static MAP: OnceLock<HashMap<Ipv4Addr, u16>> = OnceLock::new();
  MAP.get_or_init(|| {
    let raw = std::env::var(DEVICES_VAR).unwrap_or_default();
    let list = parse_devices(&raw);
    if !list.is_empty() {
      log::warn!("modo E2E ativo: descoberta substituída por {list:?}");
    }
    list.into_iter().map(|a| (*a.ip(), a.port())).collect()
  })
}

/// Modo E2E ativo (`ROKUDECK_E2E_DEVICES` com ao menos um endereço válido).
pub fn active() -> bool {
  !devices_map().is_empty()
}

/// Endereços dos servidores ECP falsos (vazio fora do modo E2E).
pub fn devices() -> Vec<SocketAddrV4> {
  let mut list: Vec<SocketAddrV4> = devices_map()
    .iter()
    .map(|(ip, port)| SocketAddrV4::new(*ip, *port))
    .collect();
  list.sort();
  list
}

/// Porta ECP de `ip`: a do modo E2E, se listado; senão 8060.
pub fn ecp_port(ip: Ipv4Addr) -> u16 {
  devices_map().get(&ip).copied().unwrap_or(ECP_PORT)
}

/// No modo E2E, só loopback pode receber comandos ECP.
pub fn blocks(ip: Ipv4Addr) -> bool {
  blocks_with(active(), ip)
}

fn blocks_with(active: bool, ip: Ipv4Addr) -> bool {
  active && !ip.is_loopback()
}

/// Pasta de dados substituta (`ROKUDECK_E2E_DATA_DIR`), se definida e não vazia.
pub fn data_dir() -> Option<PathBuf> {
  std::env::var_os(DATA_DIR_VAR)
    .filter(|v| !v.is_empty())
    .map(PathBuf::from)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn parses_loopback_with_and_without_port() {
    let list = parse_devices(" 127.0.0.1:18060 , 127.0.0.2 ");
    assert_eq!(
      list,
      vec![
        SocketAddrV4::new(Ipv4Addr::new(127, 0, 0, 1), 18060),
        SocketAddrV4::new(Ipv4Addr::new(127, 0, 0, 2), ECP_PORT),
      ]
    );
  }

  #[test]
  fn rejects_non_loopback_and_garbage() {
    assert!(parse_devices("").is_empty());
    assert!(parse_devices("192.168.1.3:8060,10.0.0.5,abc,127.0.0.1:0,:80").is_empty());
    let list = parse_devices("192.168.1.3,127.0.0.1:9000");
    assert_eq!(list, vec![SocketAddrV4::new(Ipv4Addr::LOCALHOST, 9000)]);
  }

  #[test]
  fn duplicate_ip_keeps_first() {
    let list = parse_devices("127.0.0.1:1000,127.0.0.1:2000");
    assert_eq!(list, vec![SocketAddrV4::new(Ipv4Addr::LOCALHOST, 1000)]);
  }

  #[test]
  fn guard_only_in_e2e_mode() {
    let lan = Ipv4Addr::new(192, 168, 1, 3);
    assert!(!blocks_with(false, lan));
    assert!(blocks_with(true, lan));
    assert!(!blocks_with(true, Ipv4Addr::LOCALHOST));
  }

  #[test]
  fn inert_when_unset() {
    // O processo de teste não define as variáveis.
    if std::env::var_os(DEVICES_VAR).is_none() {
      assert!(!active());
      assert_eq!(ecp_port(Ipv4Addr::new(192, 168, 1, 3)), ECP_PORT);
    }
  }
}
