//! Wake-on-LAN: monta e envia o "magic packet" para acordar a TV.

use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};

use tokio::net::UdpSocket;

/// Portas usuais de Wake-on-LAN (discard e echo).
pub const WOL_PORTS: [u16; 2] = [9, 7];

/// Converte "aa:bb:cc:dd:ee:ff", "AA-BB-CC-DD-EE-FF" ou "aabbccddeeff" em bytes.
/// Rejeita o MAC nulo (00:00:00:00:00:00) e o de broadcast.
pub fn parse_mac(s: &str) -> Option<[u8; 6]> {
  let s = s.trim();
  let parts: Vec<&str> = if s.contains(':') {
    s.split(':').collect()
  } else if s.contains('-') {
    s.split('-').collect()
  } else if s.len() == 12 && s.is_ascii() {
    (0..6).map(|i| &s[i * 2..i * 2 + 2]).collect()
  } else {
    return None;
  };
  if parts.len() != 6 {
    return None;
  }
  let mut mac = [0u8; 6];
  for (slot, part) in mac.iter_mut().zip(parts) {
    if part.len() != 2 || !part.chars().all(|c| c.is_ascii_hexdigit()) {
      return None;
    }
    *slot = u8::from_str_radix(part, 16).ok()?;
  }
  if mac == [0; 6] || mac == [0xFF; 6] {
    return None;
  }
  Some(mac)
}

/// Formato canônico guardado em disco: "aa:bb:cc:dd:ee:ff".
pub fn format_mac(mac: &[u8; 6]) -> String {
  mac
    .iter()
    .map(|b| format!("{b:02x}"))
    .collect::<Vec<_>>()
    .join(":")
}

/// Normaliza um MAC em texto; `None` se vazio, inválido ou nulo.
pub fn normalize_mac(s: &str) -> Option<String> {
  parse_mac(s).map(|m| format_mac(&m))
}

/// Magic packet: 6 bytes 0xFF seguidos de 16 repetições do MAC (102 bytes).
pub fn magic_packet(mac: &[u8; 6]) -> [u8; 102] {
  let mut p = [0xFFu8; 102];
  for chunk in p[6..].as_chunks_mut::<6>().0 {
    *chunk = *mac;
  }
  p
}

/// Broadcast /24 do IP informado (ex.: 192.168.1.3 -> 192.168.1.255).
pub fn subnet_broadcast(ip: Ipv4Addr) -> Ipv4Addr {
  let o = ip.octets();
  Ipv4Addr::new(o[0], o[1], o[2], 255)
}

fn broadcast_socket(bind: Ipv4Addr) -> std::io::Result<UdpSocket> {
  use socket2::{Domain, Protocol, Socket, Type};
  let sock = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
  sock.set_broadcast(true)?;
  sock.bind(&SocketAddr::from(SocketAddrV4::new(bind, 0)).into())?;
  sock.set_nonblocking(true)?;
  UdpSocket::from_std(sock.into())
}

/// Envia o magic packet de cada MAC para 255.255.255.255 e para o broadcast
/// /24 de `last_ip`, nas portas 9 e 7. Usa um socket genérico e, se houver,
/// outro preso à interface local da mesma /24 (no Windows o broadcast
/// limitado sai por uma única interface). Retorna quantos envios deram certo.
pub async fn send_magic_packets(
  macs: &[[u8; 6]],
  last_ip: Option<Ipv4Addr>,
  locals: &[Ipv4Addr],
) -> usize {
  let mut binds = vec![Ipv4Addr::UNSPECIFIED];
  if let Some(ip) = last_ip {
    let net = &ip.octets()[..3];
    if let Some(local) = locals.iter().find(|l| &l.octets()[..3] == net) {
      binds.push(*local);
    }
  }
  let mut targets = vec![Ipv4Addr::BROADCAST];
  if let Some(ip) = last_ip {
    targets.push(subnet_broadcast(ip));
  }

  let mut ok = 0usize;
  for bind in binds {
    let Ok(sock) = broadcast_socket(bind) else {
      continue;
    };
    for mac in macs {
      let packet = magic_packet(mac);
      for target in &targets {
        for port in WOL_PORTS {
          if sock
            .send_to(&packet, SocketAddrV4::new(*target, port))
            .await
            .is_ok()
          {
            ok += 1;
          }
        }
      }
    }
  }
  ok
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn magic_packet_layout() {
    let mac = [0x84, 0xc8, 0xa0, 0x00, 0x11, 0x22];
    let p = magic_packet(&mac);
    assert_eq!(p.len(), 102);
    assert_eq!(&p[..6], &[0xFF; 6]);
    for i in 0..16 {
      assert_eq!(&p[6 + i * 6..12 + i * 6], &mac, "repetição {i}");
    }
  }

  #[test]
  fn mac_parsing_formats() {
    let expected = [0xa8, 0x4a, 0x63, 0x0a, 0xbc, 0xfd];
    assert_eq!(parse_mac("a8:4a:63:0a:bc:fd"), Some(expected));
    assert_eq!(parse_mac("A8-4A-63-0A-BC-FD"), Some(expected));
    assert_eq!(parse_mac(" a84a630abcfd "), Some(expected));
    assert_eq!(
      normalize_mac("A8-4A-63-0A-BC-FD").as_deref(),
      Some("a8:4a:63:0a:bc:fd")
    );
  }

  #[test]
  fn mac_parsing_rejects_invalid() {
    assert_eq!(parse_mac(""), None);
    assert_eq!(parse_mac("00:00:00:00:00:00"), None);
    assert_eq!(parse_mac("ff:ff:ff:ff:ff:ff"), None);
    assert_eq!(parse_mac("a8:4a:63:0a:bc"), None);
    assert_eq!(parse_mac("a8:4a:63:0a:bc:fd:01"), None);
    assert_eq!(parse_mac("g8:4a:63:0a:bc:fd"), None);
    assert_eq!(parse_mac("a8:4a-63:0a:bc:fd"), None);
    assert_eq!(parse_mac("+8:4a:63:0a:bc:fd"), None);
    assert_eq!(parse_mac("a8:4a:63:0a:bc:fdé"), None);
    assert_eq!(
      parse_mac("a84a630abcé"),
      None,
      "12 bytes não-ASCII não pode causar pânico"
    );
  }

  #[test]
  fn broadcast_of_subnet() {
    assert_eq!(
      subnet_broadcast(Ipv4Addr::new(192, 168, 1, 3)),
      Ipv4Addr::new(192, 168, 1, 255)
    );
  }
}
