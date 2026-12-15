// [integrations] Dev mock (no Tauri): fakes the service status from the mock settings.
// Local API: port 8080 is "in use"; MQTT: host "fail" can't connect, password "wrong" is rejected.
import type { IntegrationsStatus } from "./api";

type Obj = Record<string, unknown>;
const obj = (v: unknown): Obj => (v != null && typeof v === "object" && !Array.isArray(v) ? (v as Obj) : {});

/** Random base64url token (32 bytes), like `integrations::generate_token`. */
export function mockToken(): string {
  const bytes = crypto.getRandomValues(new Uint8Array(32));
  return btoa(String.fromCharCode(...bytes)).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

/** First enable of the local API generates the token (same as the backend). */
export function mockEnsureToken(settings: Obj): void {
  const a = obj(settings.localApi);
  if (a.enabled === true && !a.token) settings.localApi = { ...a, token: mockToken() };
}

function mqttError(m: Obj): string | null {
  if (String(m.host ?? "").trim() === "fail") return "Falha ao conectar ao broker MQTT: I/O: connection refused";
  if (m.password === "wrong") return "Broker MQTT recusou o usuário ou a senha";
  return null;
}

export function mockIntegrationsStatus(settings: Obj): IntegrationsStatus {
  const a = obj(settings.localApi);
  const m = obj(settings.mqtt);
  const port = Number(a.port ?? 8765);
  const address = `${a.bindLan === true ? "0.0.0.0" : "127.0.0.1"}:${port}`;
  const apiOn = a.enabled === true && !!a.token;
  const host = String(m.host ?? "").trim();
  const mqttOn = m.enabled === true && host !== "";
  const broker = `${host}:${Number(m.port ?? 1883)}`;
  const err = mqttError(m);
  return {
    localApi: !apiOn
      ? { state: "off", address: null, error: null }
      : port === 8080
        ? { state: "error", address, error: `Porta ${port} em uso por outro programa` }
        : { state: "running", address, error: null },
    mqtt: !mqttOn
      ? { state: "off", address: null, error: null }
      : err
        ? { state: "error", address: broker, error: err }
        : { state: "running", address: broker, error: null },
  };
}

export async function mockTestMqtt(settings: Obj): Promise<void> {
  const m = obj(settings.mqtt);
  await new Promise((r) => setTimeout(r, 700));
  if (!String(m.host ?? "").trim()) throw new Error("MQTT: informe o endereço do broker");
  const err = mqttError(m);
  if (err) throw new Error(err);
}
