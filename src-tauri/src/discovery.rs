//! Descoberta automática de dispositivos Roku na rede local.
//!
//! Duas estratégias rodam em paralelo:
//! 1. SSDP (M-SEARCH `roku:ecp`) enviado por cada interface IPv4 local;
//! 2. varredura TCP da porta 8060 na /24 de cada IPv4 privado local,
//!    confirmando cada candidato com `GET /query/device-info`.
//!
//! O resultado é deduplicado pelo número de série.

use std::collections::{HashMap, HashSet};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4};
use std::sync::Arc;
use std::time::Duration;

use futures::future::join_all;
use tokio::net::{TcpStream, UdpSocket};
use tokio::sync::Semaphore;
use tokio::time::{Instant, timeout};

use crate::ecp::{self, ECP_PORT, EcpError, RokuDevice};

const SSDP_ADDR: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::new(239, 255, 255, 250), 1900);
const M_SEARCH: &[u8] = b"M-SEARCH * HTTP/1.1\r\nHost: 239.255.255.250:1900\r\nMan: \"ssdp:discover\"\r\nST: roku:ecp\r\nMX: 2\r\n\r\n";
const SSDP_WINDOW: Duration = Duration::from_millis(3000);
const SSDP_SENDS: usize = 3;
const SCAN_TIMEOUT: Duration = Duration::from_millis(300);
const SCAN_CONCURRENCY: usize = 128;
/// Limite de sub-redes varridas (máquinas com muitos adaptadores virtuais).
const MAX_SCAN_SUBNETS: usize = 6;

/// Descobre dispositivos Roku. Leva ~3-5 s.
pub async fn discover() -> Vec<RokuDevice> {
  // Testes E2E: só os servidores ECP falsos (loopback), sem tocar na LAN.
  if crate::e2e::active() {
    let checks = crate::e2e::devices()
      .into_iter()
      .map(|addr| async move { ecp::device_info(*addr.ip()).await.ok() });
    return join_all(checks).await.into_iter().flatten().collect();
  }
  let locals = local_ipv4s();
  let (ssdp_hits, scanned) = tokio::join!(ssdp_search(&locals), scan_subnets(&locals));

  let mut by_serial: HashMap<String, RokuDevice> = HashMap::new();
  let mut known_ips: HashSet<String> = HashSet::new();
  for d in scanned {
    known_ips.insert(d.ip.clone());
    by_serial.entry(d.serial.clone()).or_insert(d);
  }

  // Confirma os IPs achados via SSDP que a varredura ainda não cobriu.
  let pending: Vec<(Ipv4Addr, Option<String>)> = ssdp_hits
    .into_iter()
    .filter(|(ip, _)| !known_ips.contains(&ip.to_string()))
    .collect();
  let checks = pending.into_iter().map(|(ip, usn_serial)| async move {
    match ecp::device_info(ip).await {
      Ok(d) => Some(d),
      Err(EcpError::Unreachable) => None,
      // Respondeu ao SSDP como Roku, mas recusa consultas (modo limitado) ou
      // falhou agora: inclui mesmo assim com o que sabemos.
      Err(_) => Some(RokuDevice {
        ip: ip.to_string(),
        serial: usn_serial.unwrap_or_else(|| ip.to_string()),
        name: format!("Roku ({ip})"),
        model: String::new(),
        is_tv: false,
        power_mode: String::new(),
        macs: Vec::new(),
      }),
    }
  });
  for d in join_all(checks).await.into_iter().flatten() {
    by_serial.entry(d.serial.clone()).or_insert(d);
  }

  let mut list: Vec<RokuDevice> = by_serial.into_values().collect();
  list.sort_by(|a, b| {
    a.name
      .to_lowercase()
      .cmp(&b.name.to_lowercase())
      .then(a.ip.cmp(&b.ip))
  });
  list
}

/// IPv4 locais (sem loopback nem link-local).
pub fn local_ipv4s() -> Vec<Ipv4Addr> {
  let mut out: Vec<Ipv4Addr> = Vec::new();
  if let Ok(ifaces) = if_addrs::get_if_addrs() {
    for iface in ifaces {
      if let IpAddr::V4(ip) = iface.ip()
        && !ip.is_loopback()
        && !ip.is_link_local()
        && !ip.is_unspecified()
        && !out.contains(&ip)
      {
        out.push(ip);
      }
    }
  }
  // Coloca primeiro o IP da rota padrão (truque do UDP connect: nenhum pacote é enviado).
  if let Some(primary) = primary_ipv4() {
    match out.iter().position(|ip| *ip == primary) {
      Some(pos) => out.swap(0, pos),
      None => out.insert(0, primary),
    }
  }
  out
}

fn primary_ipv4() -> Option<Ipv4Addr> {
  let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
  s.connect("8.8.8.8:80").ok()?;
  match s.local_addr().ok()?.ip() {
    IpAddr::V4(ip) if !ip.is_unspecified() && !ip.is_loopback() => Some(ip),
    _ => None,
  }
}

// ---------------------------------------------------------------------------
// SSDP
// ---------------------------------------------------------------------------

/// Cria um socket UDP preso à interface `ip`, com multicast saindo por ela.
fn ssdp_socket(ip: Ipv4Addr) -> std::io::Result<UdpSocket> {
  use socket2::{Domain, Protocol, Socket, Type};
  let sock = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
  sock.bind(&SocketAddr::from(SocketAddrV4::new(ip, 0)).into())?;
  if !ip.is_unspecified() {
    sock.set_multicast_if_v4(&ip)?;
  }
  sock.set_multicast_ttl_v4(2)?;
  sock.set_nonblocking(true)?;
  UdpSocket::from_std(sock.into())
}

async fn ssdp_on(ip: Ipv4Addr) -> Vec<(Ipv4Addr, Option<String>)> {
  let Ok(sock) = ssdp_socket(ip) else {
    return Vec::new();
  };
  let deadline = Instant::now() + SSDP_WINDOW;
  let mut found = Vec::new();
  let mut buf = [0u8; 2048];
  let mut sent = 0usize;
  let mut next_send = Instant::now();
  loop {
    let now = Instant::now();
    if now >= deadline {
      break;
    }
    if sent < SSDP_SENDS && now >= next_send {
      let _ = sock.send_to(M_SEARCH, SSDP_ADDR).await;
      sent += 1;
      next_send = now + Duration::from_millis(400);
    }
    let wake = if sent < SSDP_SENDS {
      next_send.min(deadline)
    } else {
      deadline
    };
    match tokio::time::timeout_at(wake, sock.recv_from(&mut buf)).await {
      Ok(Ok((n, _from))) => {
        if let Some(hit) = parse_ssdp_response(&String::from_utf8_lossy(&buf[..n])) {
          found.push(hit);
        }
      }
      Ok(Err(_)) => {
        // Erros transitórios (ex.: WSAECONNRESET no Windows): segue ouvindo.
        tokio::time::sleep(Duration::from_millis(20)).await;
      }
      Err(_) => {} // timeout: hora de reenviar ou terminar
    }
  }
  found
}

async fn ssdp_search(locals: &[Ipv4Addr]) -> Vec<(Ipv4Addr, Option<String>)> {
  let mut binds: Vec<Ipv4Addr> = locals.to_vec();
  if binds.is_empty() {
    binds.push(Ipv4Addr::UNSPECIFIED);
  }
  let results = join_all(binds.into_iter().map(ssdp_on)).await;
  let mut seen = HashSet::new();
  results
    .into_iter()
    .flatten()
    .filter(|(ip, _)| seen.insert(*ip))
    .collect()
}

/// Extrai (IP, serial do USN) de uma resposta SSDP de um Roku.
pub fn parse_ssdp_response(resp: &str) -> Option<(Ipv4Addr, Option<String>)> {
  let mut location = None;
  let mut usn = None;
  let mut is_roku = false;
  for line in resp.lines() {
    let Some((k, v)) = line.split_once(':') else {
      continue;
    };
    let k = k.trim().to_ascii_lowercase();
    let v = v.trim();
    match k.as_str() {
      "location" => location = Some(v.to_string()),
      "usn" => usn = Some(v.to_string()),
      "st" if v.eq_ignore_ascii_case("roku:ecp") => is_roku = true,
      _ => {}
    }
  }
  let usn_serial = usn.as_deref().and_then(|u| {
    is_roku |= u.contains("roku:ecp");
    u.rsplit(':')
      .next()
      .map(str::trim)
      .filter(|s| !s.is_empty())
      .map(String::from)
  });
  if !is_roku {
    return None;
  }
  // LOCATION: http://192.168.1.20:8060/
  let loc = location?;
  let rest = loc
    .strip_prefix("http://")
    .or_else(|| loc.strip_prefix("HTTP://"))?;
  let host = rest.split('/').next()?;
  let ip_str = host.split(':').next()?;
  let ip: Ipv4Addr = ip_str.parse().ok()?;
  Some((ip, usn_serial))
}

// ---------------------------------------------------------------------------
// Varredura TCP
// ---------------------------------------------------------------------------

async fn scan_subnets(locals: &[Ipv4Addr]) -> Vec<RokuDevice> {
  let mut prefixes: Vec<[u8; 3]> = Vec::new();
  let mut own: HashSet<Ipv4Addr> = HashSet::new();
  for ip in locals.iter().filter(|ip| ip.is_private()) {
    own.insert(*ip);
    let o = ip.octets();
    let p = [o[0], o[1], o[2]];
    if !prefixes.contains(&p) {
      prefixes.push(p);
    }
  }
  prefixes.truncate(MAX_SCAN_SUBNETS);

  let sem = Arc::new(Semaphore::new(SCAN_CONCURRENCY));
  let tasks = prefixes
    .iter()
    .flat_map(|p| (1u8..=254).map(move |h| Ipv4Addr::new(p[0], p[1], p[2], h)));
  let probes = tasks.filter(|ip| !own.contains(ip)).map(|ip| {
    let sem = sem.clone();
    async move {
      let open = {
        let _permit = sem.acquire().await.ok()?;
        matches!(
          timeout(
            SCAN_TIMEOUT,
            TcpStream::connect(SocketAddrV4::new(ip, ECP_PORT))
          )
          .await,
          Ok(Ok(_))
        )
      };
      if !open {
        return None;
      }
      // Porta aberta: confirma que é mesmo um Roku.
      ecp::device_info(ip).await.ok()
    }
  });
  join_all(probes).await.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn ssdp_response_parsing() {
    let resp = "HTTP/1.1 200 OK\r\nCache-Control: max-age=3600\r\nST: roku:ecp\r\nUSN: uuid:roku:ecp:P0A070000007\r\nExt: \r\nServer: Roku/9.0.0 UPnP/1.0 Roku/9.0.0\r\nLOCATION: http://192.168.1.134:8060/\r\n\r\n";
    let (ip, serial) = parse_ssdp_response(resp).unwrap();
    assert_eq!(ip, Ipv4Addr::new(192, 168, 1, 134));
    assert_eq!(serial.as_deref(), Some("P0A070000007"));
  }

  #[test]
  fn ssdp_ignores_other_devices() {
    let resp = "HTTP/1.1 200 OK\r\nST: upnp:rootdevice\r\nUSN: uuid:abc::upnp:rootdevice\r\nLOCATION: http://192.168.1.1:5000/desc.xml\r\n\r\n";
    assert!(parse_ssdp_response(resp).is_none());
  }

  /// Teste manual: `cargo test discover_live -- --ignored --nocapture`
  #[tokio::test(flavor = "multi_thread")]
  #[ignore]
  async fn discover_live() {
    println!("IPs locais: {:?}", local_ipv4s());
    let start = std::time::Instant::now();
    let devices = discover().await;
    println!("{} dispositivo(s) em {:?}", devices.len(), start.elapsed());
    for d in &devices {
      println!("{d:?}");
    }
  }
}
