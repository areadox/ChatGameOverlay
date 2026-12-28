//! Verbindung zum Simulat-Streamer (<https://github.com/areadox/simulat-streamer>).
//!
//! Der Server sammelt den Chat von YouTube und Kick, das Programm zeigt ihn
//! zusammen mit dem Twitch-Chat an. Die Verbindung ist freiwillig: Twitch läuft
//! immer direkt (siehe `irc`), auch wenn der Server aus ist. Umgekehrt lassen sich die
//! Einstellungen des Programms auf dem Server ändern (siehe `remote_settings`).
//!
//! Das Protokoll ist das von Streamer.bot: `Hello` mit optionaler
//! Passwort-Abfrage, `Authenticate`, `Subscribe`, danach Ereignisse.

use std::io::ErrorKind;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use base64::Engine as _;
use eframe::egui::{Color32, Context};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tungstenite::error::ProtocolError;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

use crate::irc::{Badge, ChatMessage, EmoteSpan, Highlight, Platform, color_for};

/// Port des WebSocket-Servers, wenn in der Adresse keiner steht
const DEFAULT_PORT: u16 = 8080;
const TIMEOUT: Duration = Duration::from_secs(8);
/// Der Server schickt alle 30 Sekunden ein Ping. Kommt so lange nichts, ist die Verbindung tot.
const SILENCE: Duration = Duration::from_secs(90);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SrvStatus {
    Connecting,
    Connected { name: String },
    Failed(SrvError),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SrvError {
    BadAddress,
    Unreachable(String),
    /// Server verlangt ein Passwort, es ist aber keins eingetragen
    PasswordMissing,
    PasswordWrong,
    /// Gegenseite antwortet nicht wie erwartet
    Protocol(String),
    Closed,
}

impl SrvError {
    /// Ohne geänderte Einstellungen hilft ein neuer Versuch nicht
    fn is_final(&self) -> bool {
        matches!(self, Self::BadAddress | Self::PasswordMissing | Self::PasswordWrong)
    }
}

pub enum SrvEvent {
    Status(SrvStatus),
    Message(ChatMessage),
    Delete(String),
    ClearUser(String),
    /// Auf dem Server geänderte Einstellungen; `nr` gehört in die Antwort
    Settings { nr: u64, values: serde_json::Map<String, Value> },
}

type Ws = WebSocket<MaybeTlsStream<TcpStream>>;

/// Läuft im Hintergrund, bis `stop` gesetzt wird, und verbindet bei Abbruch neu.
///
/// `out`: Einstellungen, die zum Server sollen.
pub fn spawn(
    address: String,
    password: String,
    tx: Sender<SrvEvent>,
    out: Receiver<Value>,
    ctx: Context,
    stop: Arc<AtomicBool>,
) {
    thread::spawn(move || {
        let send = |ev: SrvEvent| {
            let _ = tx.send(ev);
            ctx.request_repaint();
        };
        let Some(url) = normalize_url(&address) else {
            send(SrvEvent::Status(SrvStatus::Failed(SrvError::BadAddress)));
            return;
        };
        let mut wait = Duration::from_secs(2);
        send(SrvEvent::Status(SrvStatus::Connecting));
        while !stop.load(Ordering::Relaxed) {
            let started = Instant::now();
            let Err(e) = session(&url, &password, &send, &out, &stop) else { return };
            let give_up = e.is_final();
            send(SrvEvent::Status(SrvStatus::Failed(e)));
            if give_up {
                return;
            }
            // lief die Verbindung eine Weile, gleich wieder kurz warten
            if started.elapsed() > Duration::from_secs(60) {
                wait = Duration::from_secs(2);
            }
            let until = Instant::now() + wait;
            while Instant::now() < until {
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                thread::sleep(Duration::from_millis(100));
            }
            wait = (wait * 2).min(Duration::from_secs(30));
        }
    });
}

/// Adresse vervollständigen, z. B. `192.168.0.49` → `ws://192.168.0.49:8080/`
pub fn normalize_url(address: &str) -> Option<String> {
    let a = address.trim();
    let (scheme, rest) = match a.split_once("://") {
        Some((s, r)) => match s.to_lowercase().as_str() {
            "ws" | "http" => ("ws", r),
            "wss" | "https" => ("wss", r),
            _ => return None,
        },
        None => ("ws", a),
    };
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    if host.is_empty() || host.contains(char::is_whitespace) {
        return None;
    }
    // Doppelpunkt in [IPv6] ist keine Portangabe
    let has_port = host.rsplit(']').next().is_some_and(|h| h.contains(':'));
    let port = if has_port || scheme == "wss" { String::new() } else { format!(":{DEFAULT_PORT}") };
    let url = format!("{scheme}://{host}{port}/{path}");
    url.parse::<tungstenite::http::Uri>().ok()?;
    Some(url)
}

/// Antwort auf die Passwort-Abfrage:
/// base64(sha256(base64(sha256(passwort + salt)) + challenge))
fn auth_answer(password: &str, salt: &str, challenge: &str) -> String {
    let hash = |s: String| base64::engine::general_purpose::STANDARD.encode(Sha256::digest(s.as_bytes()));
    hash(hash(format!("{password}{salt}")) + challenge)
}

fn open(url: &str) -> Result<Ws, SrvError> {
    let unreachable = |e: std::io::Error| SrvError::Unreachable(e.to_string());
    let uri: tungstenite::http::Uri = url.parse().map_err(|_| SrvError::BadAddress)?;
    let host = uri.host().ok_or(SrvError::BadAddress)?.trim_matches(['[', ']']);
    let port = uri.port_u16().unwrap_or(if uri.scheme_str() == Some("wss") { 443 } else { 80 });
    let mut last = None;
    for addr in (host, port).to_socket_addrs().map_err(unreachable)? {
        match TcpStream::connect_timeout(&addr, Duration::from_secs(5)) {
            Ok(tcp) => {
                let _ = tcp.set_read_timeout(Some(TIMEOUT));
                let _ = tcp.set_write_timeout(Some(TIMEOUT));
                return tungstenite::client_tls(url, tcp)
                    .map(|(ws, _)| ws)
                    .map_err(|e| SrvError::Protocol(e.to_string()));
            }
            Err(e) => last = Some(e),
        }
    }
    Err(last.map_or(SrvError::BadAddress, unreachable))
}

fn set_read_timeout(ws: &mut Ws, t: Duration) {
    let tcp = match ws.get_mut() {
        MaybeTlsStream::Plain(s) => s,
        MaybeTlsStream::Rustls(s) => s.get_mut(),
        _ => return,
    };
    let _ = tcp.set_read_timeout(Some(t));
}

enum Read {
    Json(Value),
    /// Lebenszeichen (Ping) oder etwas, das kein JSON ist
    Other,
    Nothing,
}

fn read(ws: &mut Ws) -> Result<Read, SrvError> {
    match ws.read() {
        Ok(Message::Text(t)) => Ok(serde_json::from_str(t.as_str()).map_or(Read::Other, Read::Json)),
        Ok(Message::Close(_)) => Err(SrvError::Closed),
        Ok(_) => Ok(Read::Other), // Ping beantwortet tungstenite selbst
        Err(tungstenite::Error::Io(e)) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
            Ok(Read::Nothing)
        }
        Err(
            tungstenite::Error::ConnectionClosed
            | tungstenite::Error::AlreadyClosed
            | tungstenite::Error::Protocol(ProtocolError::ResetWithoutClosingHandshake),
        ) => Err(SrvError::Closed),
        Err(e) => Err(SrvError::Protocol(e.to_string())),
    }
}

fn request(ws: &mut Ws, v: Value) -> Result<(), SrvError> {
    ws.send(Message::Text(v.to_string().into())).map_err(|e| SrvError::Protocol(e.to_string()))
}

/// Auf die erste Nachricht warten, für die `want` gilt
fn wait_for(ws: &mut Ws, want: impl Fn(&Value) -> bool) -> Result<Value, SrvError> {
    let start = Instant::now();
    while start.elapsed() < TIMEOUT {
        if let Read::Json(v) = read(ws)?
            && want(&v)
        {
            return Ok(v);
        }
    }
    Err(SrvError::Protocol("timeout".into()))
}

/// Eine Verbindung vom Aufbau bis zum Ende. `Ok` = von uns beendet.
fn session(
    url: &str,
    password: &str,
    send: &dyn Fn(SrvEvent),
    out: &Receiver<Value>,
    stop: &AtomicBool,
) -> Result<(), SrvError> {
    let mut ws = open(url)?;
    let hello = wait_for(&mut ws, |v| v["request"] == "Hello" || v["status"] == "error")?;
    if hello["status"] == "error" {
        return Err(SrvError::Protocol(hello["error"].as_str().unwrap_or("error").into()));
    }
    let auth = &hello["authentication"];
    if auth.is_object() {
        if password.is_empty() {
            return Err(SrvError::PasswordMissing);
        }
        let answer = auth_answer(
            password,
            auth["salt"].as_str().unwrap_or(""),
            auth["challenge"].as_str().unwrap_or(""),
        );
        request(&mut ws, json!({ "request": "Authenticate", "id": "auth", "authentication": answer }))?;
        if wait_for(&mut ws, |v| v["id"] == "auth")?["status"] != "ok" {
            return Err(SrvError::PasswordWrong);
        }
    }
    // Karte „ChatGameOverlay“ unter „Dienste“. Ältere Server kennen das nicht und
    // antworten mit einem Fehler – das stört nicht.
    request(
        &mut ws,
        json!({ "request": "ToolAnmelden", "id": "tool", "tool": "chatgameoverlay",
                "name": crate::APP_NAME, "version": env!("CARGO_PKG_VERSION") }),
    )?;
    request(
        &mut ws,
        json!({ "request": "Subscribe", "id": "sub", "events": {
            "YouTube": ["Message", "SuperChat", "SuperSticker", "MessageDeleted", "UserBanned", "UserTimedOut"],
            "Kick": ["ChatMessage", "RewardRedemption", "UserBanned", "UserTimedOut"],
        } }),
    )?;
    let r = wait_for(&mut ws, |v| v["id"] == "sub")?;
    if r["status"] != "ok" {
        return Err(SrvError::Protocol(r["error"].as_str().unwrap_or("Subscribe").into()));
    }
    // von einer früheren Verbindung übrig; nach `Connected` kommt der aktuelle Stand
    while out.try_recv().is_ok() {}
    let name = hello["info"]["name"].as_str().unwrap_or("").to_string();
    send(SrvEvent::Status(SrvStatus::Connected { name }));

    set_read_timeout(&mut ws, Duration::from_millis(250));
    let mut last = Instant::now();
    loop {
        if stop.load(Ordering::Relaxed) {
            let _ = ws.close(None);
            let _ = ws.flush();
            return Ok(());
        }
        while let Ok(mut v) = out.try_recv() {
            // ältere Server antworten mit einem Fehler, das stört nicht
            v["request"] = json!("ToolEinstellungen");
            v["id"] = json!("einstellungen");
            request(&mut ws, v)?;
        }
        match read(&mut ws)? {
            Read::Nothing if last.elapsed() > SILENCE => return Err(SrvError::Closed),
            Read::Nothing => continue,
            Read::Other => {}
            Read::Json(v) => {
                if let Some(ev) = to_event(&v) {
                    send(ev);
                }
            }
        }
        last = Instant::now();
    }
}

/// Kennung eines Zuschauers. Mit Plattform davor, damit ein gleichnamiger
/// Twitch-Zuschauer nicht gemeint ist.
fn user_key(platform: Platform, id: &str) -> String {
    format!("{platform:?}:{id}")
}

/// Ereignis vom Server übersetzen
fn to_event(v: &Value) -> Option<SrvEvent> {
    if v["event"]["source"] == "Tools" && v["event"]["type"] == "EinstellungenAendern" {
        let d = &v["data"];
        return Some(SrvEvent::Settings { nr: d["nr"].as_u64()?, values: d["werte"].as_object()?.clone() });
    }
    let platform = match v["event"]["source"].as_str()? {
        "YouTube" => Platform::YouTube,
        "Kick" => Platform::Kick,
        _ => return None,
    };
    let d = &v["data"];
    let text = |v: &Value| v.as_str().unwrap_or("").to_string();
    match v["event"]["type"].as_str()? {
        "Message" | "ChatMessage" | "SuperChat" | "SuperSticker" => {
            Some(SrvEvent::Message(chat_message(platform, d)?))
        }
        "RewardRedemption" => {
            // Annehmen und Ablehnen meldet der Server nicht noch einmal
            let name = text(&d["user"]);
            let user_login = user_key(platform, &text(&d["userId"]));
            Some(SrvEvent::Message(ChatMessage {
                id: text(&d["redemptionId"]),
                color: color_for(&user_login),
                user_login,
                display_name: name,
                text: text(&d["message"]),
                highlight: Some(Highlight::Reward {
                    title: text(&d["rewardName"]),
                    cost: d["rewardCost"].as_u64().unwrap_or(0),
                }),
                ..empty(platform)
            }))
        }
        "MessageDeleted" => Some(SrvEvent::Delete(text(&d["msgId"]))).filter(|_| d["msgId"].is_string()),
        "UserBanned" | "UserTimedOut" => {
            let id = d["userId"].as_str().filter(|i| !i.is_empty())?;
            Some(SrvEvent::ClearUser(user_key(platform, id)))
        }
        _ => None,
    }
}

fn empty(platform: Platform) -> ChatMessage {
    ChatMessage {
        platform,
        id: String::new(),
        user_login: String::new(),
        display_name: String::new(),
        color: Color32::GRAY,
        text: String::new(),
        is_action: false,
        system: false,
        highlight: None,
        reward_id: None,
        badges: Vec::new(),
        emotes: Vec::new(),
        // keine Twitch-Emotes über den Namen raten
        emotes_from_twitch: true,
        received: Instant::now(),
    }
}

fn chat_message(platform: Platform, d: &Value) -> Option<ChatMessage> {
    let m = &d["message"];
    let raw = m["message"].as_str()?;
    let str_of = |k: &str| m[k].as_str().filter(|s| !s.is_empty());
    let display_name = str_of("displayName").or(str_of("username")).unwrap_or("?").to_string();
    let user_login = user_key(platform, m["userId"].as_str().unwrap_or(""));

    // Text aus den Teilen zusammensetzen, damit die Emote-Positionen sicher dazu passen
    let mut text = String::new();
    let mut emotes = Vec::new();
    let mut pos = 0;
    for f in m["fragments"].as_array().into_iter().flatten() {
        let part = f["text"].as_str().unwrap_or("");
        let end = pos + part.chars().count();
        if f["type"] == "emote"
            && end > pos
            && let Some(id) = f["emote"]["id"].as_str()
            && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            emotes.push(EmoteSpan { start: pos, end, id: id.to_string() });
        }
        text.push_str(part);
        pos = end;
    }
    if text.is_empty() {
        text = raw.to_string();
    }

    let mut badges = Vec::new();
    for (key, set) in [("isBroadcaster", "broadcaster"), ("isModerator", "moderator"), ("isVip", "vip"), ("subscriber", "subscriber")] {
        if m[key] == true {
            // ohne Version: Bilder dafür gibt es nur von Twitch, hier das einfache Symbol
            badges.push(Badge::new(set, ""));
        }
    }
    Some(ChatMessage {
        id: m["msgId"].as_str().unwrap_or("").to_string(),
        color: str_of("color")
            .and_then(|c| Color32::from_hex(c).ok())
            .unwrap_or_else(|| color_for(&display_name)),
        user_login,
        display_name,
        text,
        highlight: d["formattedAmount"]
            .as_str()
            .filter(|a| !a.is_empty())
            .map(|a| Highlight::Paid { amount: a.to_string() }),
        badges,
        emotes,
        ..empty(platform)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::sync::mpsc;

    #[test]
    fn addresses() {
        let n = |a: &str| normalize_url(a);
        assert_eq!(n(" 192.168.0.49 ").as_deref(), Some("ws://192.168.0.49:8080/"));
        assert_eq!(n("server:9000").as_deref(), Some("ws://server:9000/"));
        assert_eq!(n("ws://10.0.0.2:8080/u/anna").as_deref(), Some("ws://10.0.0.2:8080/u/anna"));
        assert_eq!(n("https://bot.example.org/u/anna").as_deref(), Some("wss://bot.example.org/u/anna"));
        assert_eq!(n("[::1]").as_deref(), Some("ws://[::1]:8080/"));
        assert!(n("").is_none());
        assert!(n("mein server").is_none());
        assert!(n("ftp://x").is_none());
    }

    fn event(source: &str, kind: &str, data: Value) -> Option<SrvEvent> {
        to_event(&json!({ "event": { "source": source, "type": kind }, "data": data }))
    }

    #[test]
    fn kick_message_with_emote() {
        let d = json!({ "message": { "msgId": "k1", "userId": "7", "username": "karl@kick", "displayName": "Karl",
            "message": "Grüße hypeE!", "color": "#53FC18", "isModerator": true, "subscriber": false,
            "fragments": [{ "type": "text", "text": "Grüße " }, { "type": "emote", "text": "hypeE", "emote": { "id": "123" } },
                          { "type": "text", "text": "!" }] } });
        let Some(SrvEvent::Message(m)) = event("Kick", "ChatMessage", d) else { panic!() };
        assert_eq!((m.platform, m.text.as_str(), m.display_name.as_str()), (Platform::Kick, "Grüße hypeE!", "Karl"));
        assert_eq!(m.emotes, vec![EmoteSpan { start: 6, end: 11, id: "123".into() }]);
        assert_eq!(m.badges, vec![Badge::new("moderator", "")]);
        assert_eq!(m.color, Color32::from_rgb(0x53, 0xFC, 0x18));
        // Bann trifft genau diesen Zuschauer
        let Some(SrvEvent::ClearUser(u)) = event("Kick", "UserBanned", json!({ "userId": "7" })) else { panic!() };
        assert_eq!(u, m.user_login);
    }

    #[test]
    fn youtube_super_chat_and_delete() {
        let d = json!({ "message": { "msgId": "y1", "userId": "UC1", "displayName": "Mia", "message": "Weiter so" },
            "formattedAmount": "5,00 €" });
        let Some(SrvEvent::Message(m)) = event("YouTube", "SuperChat", d) else { panic!() };
        assert_eq!(m.highlight, Some(Highlight::Paid { amount: "5,00 €".into() }));
        assert!(matches!(event("YouTube", "MessageDeleted", json!({ "msgId": "y1" })), Some(SrvEvent::Delete(i)) if i == "y1"));
        // Twitch kommt nicht vom Server
        assert!(event("Twitch", "ChatMessage", json!({ "message": { "message": "x" } })).is_none());
    }

    /// Kleiner Server, der sich wie der Simulat-Streamer verhält
    fn fake_server(password: &'static str) -> String {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap().to_string();
        thread::spawn(move || {
            let mut ws = tungstenite::accept(l.accept().unwrap().0).unwrap();
            let say = |ws: &mut WebSocket<TcpStream>, v: Value| ws.send(Message::Text(v.to_string().into())).unwrap();
            say(&mut ws, json!({ "request": "Hello", "info": { "name": "Test" },
                "authentication": { "salt": "s", "challenge": "c" } }));
            while let Ok(m) = ws.read() {
                let Ok(v) = serde_json::from_str::<Value>(m.to_text().unwrap_or("")) else { continue };
                let ok = match v["request"].as_str() {
                    Some("Authenticate") => v["authentication"] == auth_answer(password, "s", "c"),
                    Some("ToolAnmelden") => false, // älterer Server
                    _ => true,
                };
                say(&mut ws, json!({ "id": v["id"], "status": if ok { "ok" } else { "error" }, "error": "x" }));
                if v["request"] == "Subscribe" {
                    say(&mut ws, json!({ "event": { "source": "YouTube", "type": "Message" },
                        "data": { "message": { "msgId": "1", "userId": "u", "displayName": "Mia", "message": "Hallo" } } }));
                }
            }
        });
        addr
    }

    fn run(address: String, password: &str) -> (mpsc::Receiver<SrvEvent>, Arc<AtomicBool>) {
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let (_, out) = mpsc::channel();
        spawn(address, password.into(), tx, out, Context::default(), stop.clone());
        assert!(matches!(rx.recv_timeout(TIMEOUT), Ok(SrvEvent::Status(SrvStatus::Connecting))));
        (rx, stop)
    }

    #[test]
    fn full_session() {
        let (rx, stop) = run(fake_server("geheim"), "geheim");
        assert!(matches!(rx.recv_timeout(TIMEOUT), Ok(SrvEvent::Status(SrvStatus::Connected { name })) if name == "Test"));
        assert!(matches!(rx.recv_timeout(TIMEOUT), Ok(SrvEvent::Message(m)) if m.text == "Hallo"));
        stop.store(true, Ordering::Relaxed);
    }

    #[test]
    fn wrong_or_missing_password() {
        for (pw, want) in [("falsch", SrvError::PasswordWrong), ("", SrvError::PasswordMissing)] {
            let (rx, _stop) = run(fake_server("geheim"), pw);
            assert!(matches!(rx.recv_timeout(TIMEOUT), Ok(SrvEvent::Status(SrvStatus::Failed(e))) if e == want));
            // kein neuer Versuch, der Thread ist zu Ende
            assert!(rx.recv_timeout(TIMEOUT).is_err());
        }
    }
}
