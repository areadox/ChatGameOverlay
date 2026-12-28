//! Einstellungen, die man auf dem Simulat-Streamer im Reiter des Programms ändern kann (`ToolEinstellungen`).
//!
//! Nur was hier steht, geht zum Server, und nur das nimmt das Programm von dort an. Die Twitch-Anmeldung
//! und die Verbindung zum Server selbst bleiben im Programm.

use serde_json::{Map, Value, json};

use crate::Config;
use crate::i18n::Lang;

fn t(de: &str, en: &str) -> Value {
    json!({ "de": de, "en": en })
}

fn field(id: &str, name: Value, kind: &str, value: Value) -> Value {
    json!({ "id": id, "name": name, "art": kind, "wert": value })
}

fn switch(id: &str, name: Value, value: bool) -> Value {
    field(id, name, "schalter", json!(value))
}

fn number(id: &str, name: Value, value: u32, (min, max): (u32, u32), unit: &str) -> Value {
    let mut f = field(id, name, "zahl", json!(value));
    f["min"] = json!(min);
    f["max"] = json!(max);
    f["schritt"] = json!(1);
    if !unit.is_empty() {
        f["einheit"] = json!(unit);
    }
    f
}

fn hint(mut f: Value, text: Value) -> Value {
    f["hilfe"] = text;
    f
}

// Grenzen wie bei den Reglern im Einstellungsfenster
const FONT: (u32, u32) = (10, 40);
const PERCENT: (u32, u32) = (0, 100);
const FADE: (u32, u32) = (0, 300);
const MESSAGES: (u32, u32) = (20, 500);

pub fn describe(c: &Config) -> Value {
    let [r, g, b] = c.highlight_color;
    let mut language = field("language", json!("Sprache / Language"), "auswahl", json!(if c.language == Lang::De { "de" } else { "en" }));
    language["optionen"] = json!([{ "id": "de", "name": "Deutsch" }, { "id": "en", "name": "English" }]);
    json!([
        { "titel": t("Chat", "Chat"), "felder": [
            field("channel", t("Twitch-Kanal", "Twitch channel"), "text", json!(c.channel)),
            switch("show_youtube", t("Chat von YouTube zeigen", "Show YouTube chat"), c.show_youtube),
            switch("show_kick", t("Chat von Kick zeigen", "Show Kick chat"), c.show_kick),
            number("max_messages", t("Max. Nachrichten", "Max. messages"), c.max_messages as u32, MESSAGES, ""),
        ] },
        { "titel": t("Aussehen", "Appearance"), "felder": [
            number("font_size", t("Schriftgröße", "Font size"), c.font_size.round() as u32, FONT, ""),
            number("bg_opacity", t("Hintergrund", "Background"), (c.bg_opacity * 100.0).round() as u32, PERCENT, "%"),
            hint(
                number("fade_seconds", t("Ausblenden nach", "Fade out after"), c.fade_seconds, FADE, "s"),
                t("Im fixierten Modus verschwinden Nachrichten nach dieser Zeit. 0 = nie.", "In locked mode, messages disappear after this time. 0 = never."),
            ),
            switch("auto_hide_bg", t("Hintergrund ausblenden, wenn keine Nachricht sichtbar ist", "Hide background when no message is visible"), c.auto_hide_bg),
            switch("show_badges", t("Abzeichen anzeigen", "Show badges"), c.show_badges),
            switch("emote_images", t("Emotes als Bild anzeigen", "Show emotes as images"), c.emote_images),
            switch("third_party_emotes", t("Emotes von BetterTTV, FrankerFaceZ und 7TV", "Emotes from BetterTTV, FrankerFaceZ and 7TV"), c.third_party_emotes),
        ] },
        { "titel": t("Kanalpunkte", "Channel points"), "felder": [
            switch("show_redemptions", t("Einlösungen im Chat anzeigen", "Show redemptions in chat"), c.show_redemptions),
            switch("mark_highlighted", t("„Nachricht hervorheben“ farbig markieren", "Mark “Highlight my message” in color"), c.mark_highlighted),
            field("highlight_color", t("Farbe", "Color"), "farbe", json!(format!("#{r:02x}{g:02x}{b:02x}"))),
        ] },
        { "titel": t("Fenster und Programm", "Window and program"), "felder": [
            switch("start_locked", t("Beim Start gleich fixieren", "Start locked"), c.start_locked),
            switch("keep_on_top", t("Chatfenster automatisch im Vordergrund halten", "Keep chat window in front automatically"), c.keep_on_top),
            switch("auto_update_check", t("Beim Start nach neuer Version suchen", "Check for a new version on start"), c.auto_update_check),
            language,
        ] },
    ])
}

/// Geänderte Werte vom Server übernehmen. Bei einem Fehler bleibt `c` unverändert.
pub fn apply(c: &mut Config, values: &Map<String, Value>) -> Result<(), String> {
    let mut n = c.clone();
    let l = c.language;
    for (id, v) in values {
        let wrong = || format!("{} {id}", l.t("Ungültiger Wert für", "Invalid value for"));
        let on = || v.as_bool().ok_or_else(wrong);
        let num = |(min, max): (u32, u32)| {
            v.as_f64().map(|x| x.round()).filter(|x| *x >= min as f64 && *x <= max as f64).map(|x| x as u32).ok_or_else(wrong)
        };
        match id.as_str() {
            "channel" => {
                let name = v.as_str().ok_or_else(wrong)?.trim().trim_start_matches('#').to_lowercase();
                if name.len() > 25 || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                    return Err(wrong());
                }
                n.channel = name;
            }
            "show_youtube" => n.show_youtube = on()?,
            "show_kick" => n.show_kick = on()?,
            "max_messages" => n.max_messages = num(MESSAGES)? as usize,
            "font_size" => n.font_size = num(FONT)? as f32,
            "bg_opacity" => n.bg_opacity = num(PERCENT)? as f32 / 100.0,
            "fade_seconds" => n.fade_seconds = num(FADE)?,
            "auto_hide_bg" => n.auto_hide_bg = on()?,
            "show_badges" => n.show_badges = on()?,
            "emote_images" => n.emote_images = on()?,
            "third_party_emotes" => n.third_party_emotes = on()?,
            "show_redemptions" => n.show_redemptions = on()?,
            "mark_highlighted" => n.mark_highlighted = on()?,
            "highlight_color" => {
                let hex = v.as_str().and_then(|s| s.strip_prefix('#')).filter(|h| h.len() == 6);
                let [_, r, g, b] = hex.and_then(|h| u32::from_str_radix(h, 16).ok()).ok_or_else(wrong)?.to_be_bytes();
                n.highlight_color = [r, g, b];
            }
            "start_locked" => n.start_locked = on()?,
            "keep_on_top" => n.keep_on_top = on()?,
            "auto_update_check" => n.auto_update_check = on()?,
            "language" => {
                n.language = match v.as_str() {
                    Some("de") => Lang::De,
                    Some("en") => Lang::En,
                    _ => return Err(wrong()),
                }
            }
            _ => return Err(format!("{} {id}", l.t("Unbekannte Einstellung:", "Unknown setting:"))),
        }
    }
    *c = n;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_field_round_trips() {
        let mut c = Config { server_password: "GEHEIM".into(), server_address: "GEHEIM".into(), ..Config::default() };
        let d = describe(&c);
        assert!(!d.to_string().contains("GEHEIM"));
        for f in d.as_array().unwrap().iter().flat_map(|g| g["felder"].as_array().unwrap()) {
            apply(&mut c, json!({ f["id"].as_str().unwrap(): f["wert"] }).as_object().unwrap()).unwrap();
        }
        assert_eq!(describe(&c), d);
    }

    #[test]
    fn rejects_unknown_and_invalid() {
        let mut c = Config::default();
        let mut set = |v: Value| apply(&mut c, v.as_object().unwrap()).map(|()| c.clone());
        let n = set(json!({ "channel": " #Anna_1 ", "highlight_color": "#0a0B0c", "bg_opacity": 50 })).unwrap();
        assert_eq!((n.channel.as_str(), n.highlight_color, n.bg_opacity), ("anna_1", [10, 11, 12], 0.5));
        for v in [
            json!({ "server_password": "x" }),
            json!({ "server_on": false }),
            json!({ "font_size": 400 }),
            json!({ "channel": "a b" }),
            json!({ "highlight_color": "rot" }),
            json!({ "show_kick": 1 }),
        ] {
            assert!(set(v).is_err());
        }
    }
}
