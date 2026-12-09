//! Gewindespiel – SolidCraft-Plugin für druckbare Gewinde.
//!
//! Automatisiert den Workaround für 3D-gedruckte Gewinde:
//! * Custom-V-Gewinde mit flachem Flankenwinkel (Standard 90°) statt 60°,
//! * Spiel pro Seite: Innengewinde-Nenndurchmesser + 2·Spiel, Bolzen − 2·Spiel,
//! * Gewinde modelliert, Fasen an beiden freien Enden, optional bis zum Sacklochboden,
//! * Prüfung, dass nach Abzug des Spiels noch tragende Flanke übrig bleibt,
//! * Kalibrier-Teststück: ein Bolzen und drei Muttern mit abgestuftem Spiel.

wit_bindgen::generate!({
    world: "plugin",
    path: "wit",
});

use craft::plugin::commands;
use craft::plugin::control;
use craft::plugin::types::{CommandFailure, FieldFailure, PluginError};
use exports::craft::plugin::entry::Guest;
use serde_json::{json, Value};
use std::f64::consts::PI;

struct Plugin;

impl Guest for Plugin {
    fn execute(entry: String, params: String) -> Result<String, PluginError> {
        let p: Value = if params.trim().is_empty() {
            json!({})
        } else {
            serde_json::from_str(&params).map_err(|e| invalid("params", &e.to_string()))?
        };
        let out = match entry.as_str() {
            "thread" => thread_on_face(&p)?,
            "calibration" => calibration(&p)?,
            other => return Err(invalid("entry", &format!("unbekannter Eintrag `{other}`"))),
        };
        Ok(out.to_string())
    }
}

export!(Plugin);

// ---------------------------------------------------------------- helpers

fn invalid(field: &str, reason: &str) -> PluginError {
    PluginError::InvalidInput(FieldFailure { field: field.into(), reason: reason.into() })
}

fn failed(command: &str, reason: &str) -> PluginError {
    PluginError::CommandFailed(CommandFailure { command: command.into(), reason: reason.into() })
}

fn run(cmd: &str, args: Value) -> Result<Value, PluginError> {
    let out = commands::run(cmd, &args.to_string())?;
    serde_json::from_str(&out).map_err(|e| failed(cmd, &format!("unlesbare Antwort: {e}")))
}

fn check_cancel() -> Result<(), PluginError> {
    if control::cancelled() { Err(PluginError::Cancelled) } else { Ok(()) }
}

fn err_text(e: &PluginError) -> String {
    match e {
        PluginError::CommandFailed(f) => f.reason.clone(),
        PluginError::InvalidInput(f) | PluginError::InvalidManifest(f) => f.reason.clone(),
        PluginError::PermissionDenied(s)
        | PluginError::LimitExceeded(s)
        | PluginError::Trap(s)
        | PluginError::Unsupported(s) => s.clone(),
        PluginError::Cancelled => "abgebrochen".into(),
    }
}

fn num(p: &Value, key: &str, default: f64) -> f64 {
    p.get(key).and_then(Value::as_f64).unwrap_or(default)
}

fn text<'a>(p: &'a Value, key: &str, default: &'a str) -> &'a str {
    p.get(key).and_then(Value::as_str).unwrap_or(default)
}

fn flag(p: &Value, key: &str, default: bool) -> bool {
    p.get(key).and_then(Value::as_bool).unwrap_or(default)
}

/// ISO-Regelgewinde (ISO 261): Nenndurchmesser, Steigung
const ISO: &[(f64, f64)] = &[
    (3.0, 0.5), (4.0, 0.7), (5.0, 0.8), (6.0, 1.0), (8.0, 1.25), (10.0, 1.5), (12.0, 1.75),
    (16.0, 2.0), (20.0, 2.5), (24.0, 3.0), (30.0, 3.5), (36.0, 4.0), (42.0, 4.5), (48.0, 5.0),
    (56.0, 5.5), (64.0, 6.0),
];

fn iso_size(size: &str) -> Option<(f64, f64)> {
    let d: f64 = size.strip_prefix('M')?.parse().ok()?;
    ISO.iter().find(|(dd, _)| (*dd - d).abs() < 1e-9).copied()
}

/// Regelsteigung zum Durchmesser; bei flachen Flanken (≥ 80°) 1,5-fach, auf 0,25 mm gerundet,
/// damit nach Abzug des Spiels genug Flanke trägt.
fn auto_pitch(d: f64, angle: f64) -> f64 {
    let iso = ISO.iter().rev().find(|(dd, _)| d + 0.3 >= *dd).map_or(0.5, |t| t.1);
    if angle >= 80.0 {
        ((iso * 1.5) / 0.25).round().max(2.0) * 0.25
    } else {
        iso
    }
}

/// Tragtiefe des Grundprofils nach ISO 68-1 (5/8 H) für beliebigen Flankenwinkel, radial in mm.
fn flank_depth(pitch: f64, angle_deg: f64) -> f64 {
    0.625 * pitch / (2.0 * (angle_deg.to_radians() / 2.0).tan())
}

fn flank_angle(p: &Value) -> Result<f64, PluginError> {
    let a = match p.get("flank") {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(90.0),
        _ => match text(p, "flank", "90") {
            "90" => 90.0,
            "60" => 60.0,
            "custom" => num(p, "flank_angle", 90.0),
            other => return Err(invalid("flank", &format!("unbekannter Flankenwinkel `{other}`"))),
        },
    };
    if !(20.0..=90.0).contains(&a) {
        return Err(invalid("flank_angle", "Der Flankenwinkel muss zwischen 20° und 90° liegen."));
    }
    Ok(a)
}

fn pitch_for(p: &Value, size: &str, d: f64, angle: f64) -> f64 {
    match p.get("pitch").and_then(Value::as_f64) {
        Some(v) if v > 0.0 => v,
        _ => match iso_size(size) {
            Some((_, iso)) if angle < 80.0 => iso,
            _ => auto_pitch(d, angle),
        },
    }
}

/// Zahl kompakt (max. 3 Nachkommastellen, ohne Nullen) – für die Gewindebezeichnung.
fn fmt(v: f64) -> String {
    let s = format!("{:.3}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.to_string() }
}

/// Wie `fmt`, aber mit Dezimalkomma – für Texte an den Anwender.
fn de(v: f64) -> String {
    fmt(v).replace('.', ",")
}

fn designation(d: f64, pitch: f64, angle: f64) -> String {
    format!("Custom {}x{}x{}", fmt(d), fmt(pitch), fmt(angle))
}

/// Prüft die Flankenüberdeckung zwischen Gewinde und Gegenstück (Gegenstück mit `other` Spiel).
/// Gibt die Überdeckung in Prozent zurück.
fn check_overlap(
    pitch: f64, angle: f64, clearance: f64, other: f64, field: &str, hints: &mut Vec<String>,
) -> Result<f64, PluginError> {
    let depth = flank_depth(pitch, angle);
    let overlap = depth - clearance - other;
    let pct = (overlap / depth * 100.0).round();
    if overlap <= 0.15 * depth {
        return Err(invalid(field, &format!(
            "Ein Spiel von {} mm lässt bei Steigung {} mm und {}° keine tragende Flanke übrig \
             (Gewindetiefe nur {} mm pro Seite). Gröbere Steigung oder weniger Spiel wählen.",
            de(clearance + other), de(pitch), de(angle), de(depth)
        )));
    }
    if overlap < 0.5 * depth {
        hints.push(format!(
            "Nur noch {pct} % Flankenüberdeckung (Gewindetiefe {} mm, Spiel {} mm): \
             das Gewinde hält wenig. Gröbere Steigung oder weniger Spiel erwägen.",
            de(depth), de(clearance + other)
        ));
    }
    Ok(pct)
}

fn general_hints(hints: &mut Vec<String>, pitch: f64, angle: f64, d: f64) {
    if flank_depth(pitch, angle) < 0.4 {
        hints.push(format!(
            "Gewindetiefe nur {} mm pro Seite: für FDM (0,4-mm-Düse) sehr fein. Gröbere Steigung wählen.",
            de(flank_depth(pitch, angle))
        ));
    }
    if angle < 50.0 {
        hints.push("Flankenwinkel unter 50° ergibt steile Überhänge – 90° druckt ohne Stützen deutlich sauberer.".into());
    }
    if d < 5.0 {
        hints.push("Gewinde unter Ø 5 mm sind im FDM-Druck kaum belastbar.".into());
    }
}

/// Hinweise und Warnungen aus der Antwort von solid.thread an den Anwender weiterreichen.
fn host_warnings(result: &Value, hints: &mut Vec<String>) {
    for key in ["warning", "warnings"] {
        match result.get(key) {
            Some(Value::String(s)) if !s.is_empty() => hints.push(format!("SolidCraft: {s}")),
            Some(Value::Array(a)) => {
                for w in a.iter().filter_map(Value::as_str) {
                    hints.push(format!("SolidCraft: {w}"));
                }
            }
            _ => {}
        }
    }
}

// ---------------------------------------------------------------- vectors

type V3 = [f64; 3];

fn v3(v: &Value) -> Option<V3> {
    let a = v.as_array()?;
    if a.len() != 3 {
        return None;
    }
    Some([a[0].as_f64()?, a[1].as_f64()?, a[2].as_f64()?])
}
fn sub(a: V3, b: V3) -> V3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn add(a: V3, b: V3) -> V3 { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
fn mul(a: V3, s: f64) -> V3 { [a[0] * s, a[1] * s, a[2] * s] }
fn dot(a: V3, b: V3) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn len(a: V3) -> f64 { dot(a, a).sqrt() }
fn unit(a: V3) -> V3 { let l = len(a); if l > 0.0 { mul(a, 1.0 / l) } else { a } }

// ---------------------------------------------------------------- face analysis

struct Cyl {
    origin: V3,
    axis: V3,
    radius: f64,
}

struct FaceInfo {
    body: String,
    point: V3,
    radius: f64,
    /// Some(true) = Bohrung, Some(false) = Welle, None = nicht eindeutig
    internal: Option<bool>,
    from_near: V3,
    from_far: V3,
    length: f64,
    partial: bool,
}

fn parse_pick(p: &Value) -> Result<(String, V3, Option<u64>), PluginError> {
    let face = p.get("face").ok_or_else(|| invalid("face", "Bitte eine zylindrische Fläche wählen."))?;
    let pick = match face {
        Value::Array(a) => a.first().cloned().unwrap_or(Value::Null),
        other => other.clone(),
    };
    let body = pick
        .get("body")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid("face", "Auswahl ohne Körper – bitte die Fläche erneut wählen."))?
        .to_string();
    let point = pick
        .get("point")
        .and_then(v3)
        .ok_or_else(|| invalid("face", "Auswahl ohne Punkt – bitte die Fläche erneut wählen."))?;
    Ok((body, point, pick.get("index").and_then(Value::as_u64)))
}

fn cyl_of(f: &Value) -> Option<Cyl> {
    let c = f.get("cylinder")?;
    let r = c.get("radius")?.as_f64()?;
    if r <= 0.0 {
        return None;
    }
    Some(Cyl { origin: v3(c.get("origin")?)?, axis: unit(v3(c.get("axis")?)?), radius: r })
}

fn radial_dist(c: &Cyl, p: V3) -> f64 {
    let d = sub(p, c.origin);
    len(sub(d, mul(c.axis, dot(d, c.axis))))
}

/// Winkelabdeckung einer Zylinder-Teilfläche aus dem Achsabstand ihres Schwerpunkts:
/// ρ/r = sin(φ/2)/(φ/2). Vollzylinder (ρ = 0) → 2π, Halbschale (2/π) → π.
fn angular_span(rho_over_r: f64) -> f64 {
    let q = rho_over_r.clamp(0.0, 1.0);
    let (mut lo, mut hi) = (1e-6_f64, PI);
    for _ in 0..50 {
        let x = 0.5 * (lo + hi);
        if x.sin() / x > q { lo = x } else { hi = x }
    }
    lo + hi
}

fn surface_name(f: &Value) -> &str {
    match f.get("surface_type").and_then(Value::as_str).unwrap_or("andere") {
        "plane" => "eine Ebene",
        "cone" => "ein Kegel (Fase/Senkung)",
        "sphere" => "eine Kugel",
        "torus" => "ein Torus (Verrundung)",
        "spline" => "eine Freiformfläche",
        _ => "keine Zylinderfläche",
    }
}

fn analyse_face(body: &str, point: V3, index: Option<u64>) -> Result<FaceInfo, PluginError> {
    let faces = run("model.faces", json!({ "body": body }))?;
    let list = faces
        .get("faces")
        .and_then(Value::as_array)
        .ok_or_else(|| failed("model.faces", "keine Flächenliste"))?;

    // 1. die angeklickte Fläche: per Index, sonst die nächstgelegene Zylinderfläche
    let picked = index.and_then(|i| {
        list.iter().find(|f| f.get("index").and_then(Value::as_u64) == Some(i))
    });
    let cyl = match picked {
        Some(f) => cyl_of(f).ok_or_else(|| {
            invalid("face", &format!(
                "Die gewählte Fläche ist {} – bitte einen Wellenmantel oder eine Bohrungswand wählen.",
                surface_name(f)
            ))
        })?,
        None => {
            let mut best: Option<(f64, Cyl)> = None;
            for f in list {
                if let Some(c) = cyl_of(f) {
                    let e = (radial_dist(&c, point) - c.radius).abs();
                    if best.as_ref().map_or(true, |(b, _)| e < *b) {
                        best = Some((e, c));
                    }
                }
            }
            let (err, c) = best.ok_or_else(|| {
                invalid("face", "Bitte eine zylindrische Fläche wählen (Wellenmantel oder Bohrungswand).")
            })?;
            if err > 0.05 {
                return Err(invalid("face",
                    "Der Klickpunkt liegt nicht auf einer glatten Zylinderfläche (trägt sie schon ein Gewinde?); bitte neu wählen."));
            }
            c
        }
    };

    // 2. Ausdehnung längs der Achse: je koaxiale Teilfläche ein Intervall aus Fläche und Winkelabdeckung,
    //    dann nur die Intervalle zusammenfassen, die mit dem Klickpunkt zusammenhängen.
    let t_p = dot(sub(point, cyl.origin), cyl.axis);
    let mut parts: Vec<(f64, f64, f64)> = Vec::new(); // (lo, hi, phi)
    for f in list {
        let Some(c) = cyl_of(f) else { continue };
        let coaxial = (c.radius - cyl.radius).abs() < 1e-4
            && dot(c.axis, cyl.axis).abs() > 0.9999
            && radial_dist(&cyl, c.origin) < 1e-4;
        if !coaxial {
            continue;
        }
        let area = f.get("area").and_then(Value::as_f64).unwrap_or(0.0);
        let Some(cen) = f.get("centroid").and_then(v3) else { continue };
        if area <= 0.0 {
            continue;
        }
        let phi = angular_span(radial_dist(&cyl, cen) / cyl.radius);
        let l = area / (cyl.radius * phi);
        let t = dot(sub(cen, cyl.origin), cyl.axis);
        parts.push((t - l / 2.0, t + l / 2.0, phi));
    }
    let eps = 1e-3;
    let Some(seed) = parts.iter().position(|(lo, hi, _)| t_p >= lo - 0.05 && t_p <= hi + 0.05) else {
        return Err(invalid("face",
            "Die gewählte Fläche ist kein glatter Zylinder – trägt sie schon ein Gewinde? \
             Ein vorhandenes Gewinde über sein Feature in der Timeline ändern."));
    };
    let (mut t_lo, mut t_hi) = (parts[seed].0, parts[seed].1);
    let mut used = vec![false; parts.len()];
    used[seed] = true;
    loop {
        let mut grew = false;
        for (i, (lo, hi, _)) in parts.iter().enumerate() {
            if !used[i] && *lo <= t_hi + eps && *hi >= t_lo - eps {
                used[i] = true;
                t_lo = t_lo.min(*lo);
                t_hi = t_hi.max(*hi);
                grew = true;
            }
        }
        if !grew {
            break;
        }
    }
    // Winkelabdeckung im Bereich des Klickpunkts
    let phi_at_pick: f64 = parts
        .iter()
        .zip(&used)
        .filter(|((lo, hi, _), u)| **u && t_p >= lo - 0.05 && t_p <= hi + 0.05)
        .map(|((_, _, phi), _)| phi)
        .sum();
    let partial = phi_at_pick < 1.9 * PI;
    let length = t_hi - t_lo;

    let radial = sub(sub(point, cyl.origin), mul(cyl.axis, t_p));
    let u = unit(radial);
    let at = |t: f64| add(add(cyl.origin, mul(cyl.axis, t)), mul(u, cyl.radius));
    let (near, far) = if (t_p - t_lo).abs() <= (t_hi - t_p).abs() { (t_lo, t_hi) } else { (t_hi, t_lo) };

    // 3. Innen oder außen: beidseitig der Fläche messen, nie raten.
    let delta = (cyl.radius * 0.1).min(0.3);
    let cls = run(
        "inspect.classify_points",
        json!({ "body": body, "points": [add(point, mul(u, delta)), sub(point, mul(u, delta))] }),
    )?;
    let class = |i: usize| {
        cls.get("results")
            .and_then(|r| r.get(i))
            .and_then(|r| r.get("class"))
            .and_then(Value::as_str)
            .unwrap_or("")
    };
    let internal = match (class(0), class(1)) {
        ("inside", "outside") => Some(true),
        ("outside", "inside") => Some(false),
        _ => None,
    };

    Ok(FaceInfo {
        body: body.to_string(),
        point,
        radius: cyl.radius,
        internal,
        from_near: at(near),
        from_far: at(far),
        length,
        partial,
    })
}

// ---------------------------------------------------------------- core thread call

struct ThreadSpec {
    body: String,
    point: V3,
    from: V3,
    from_alt: Option<V3>,
    designation: String,
    chamfer: bool,
    to_bottom: bool,
    length: f64,
    hand: String,
    starts: i64,
    name: String,
}

fn thread_args(s: &ThreadSpec, from: Option<V3>, with_bottom: bool, with_tip: bool) -> Value {
    let mut a = json!({
        "name": s.name,
        "faces": [{ "body": s.body, "point": s.point }],
        "series": "custom",
        "designation": s.designation,
        "modeled": true,
        "hand": s.hand,
        "starts": s.starts,
        "tip": if s.chamfer && with_tip { "both" } else { "none" },
    });
    if let Some(f) = from {
        a["from"] = json!(f);
    }
    if s.length > 0.0 {
        a["extent"] = json!("length");
        a["length"] = json!(s.length);
    }
    if with_bottom {
        a["to_bottom"] = json!(true);
    }
    a
}

/// Führt solid.thread aus und weicht aus, wo das Teil oder diese SolidCraft-Version es verlangt:
/// to_bottom abgelehnt → ohne; Startende nicht frei → anderes Ende → Host wählt selbst → ohne Fase.
fn make_thread(s: &ThreadSpec, hints: &mut Vec<String>) -> Result<Value, PluginError> {
    let mut bottom = s.to_bottom;
    let mut tip = true;
    // Startpunkte der Reihe nach: gewähltes Ende, anderes Ende, Host entscheidet
    let mut froms: Vec<Option<V3>> = vec![Some(s.from)];
    if let Some(alt) = s.from_alt {
        froms.push(Some(alt));
    }
    froms.push(None);
    let mut fi = 0;
    for _ in 0..8 {
        check_cancel()?;
        match run("solid.thread", thread_args(s, froms[fi], bottom, tip)) {
            Ok(v) => {
                if fi > 0 {
                    hints.push("Das angeklickte Ende ist nicht frei: das Gewinde beginnt am anderen Ende der Fläche.".into());
                }
                if s.to_bottom && !bottom {
                    hints.push("„Bis zum Boden“ war nicht möglich: das Gewinde endet knapp über dem Sacklochboden.".into());
                }
                if s.chamfer && !tip {
                    hints.push("Keine Fase: keines der Gewindeenden ist frei.".into());
                }
                host_warnings(&v, hints);
                return Ok(v);
            }
            Err(PluginError::Cancelled) => return Err(PluginError::Cancelled),
            Err(e) => {
                let t = err_text(&e);
                if bottom && t.contains("to_bottom") {
                    bottom = false;
                } else if t.contains("free end") && fi + 1 < froms.len() {
                    fi += 1;
                } else if t.contains("free end") && tip {
                    tip = false;
                    fi = 0;
                } else if t.contains("free end") {
                    return Err(failed("solid.thread",
                        "Keines der beiden Flächenenden ist frei (beidseitig Schulter oder Boden). \
                         Gewindelänge kürzer wählen oder die Fläche an einem Ende öffnen."));
                } else {
                    return Err(failed("solid.thread", &format!("Gewinde konnte nicht erzeugt werden: {t}")));
                }
            }
        }
    }
    Err(failed("solid.thread", "Gewinde konnte nicht erzeugt werden."))
}

// ---------------------------------------------------------------- entry: thread

fn thread_on_face(p: &Value) -> Result<Value, PluginError> {
    control::progress(0.1, "Fläche vermessen");
    let (body, point, index) = parse_pick(p)?;
    let info = analyse_face(&body, point, index)?;

    if info.partial {
        return Err(invalid("face",
            "Die Fläche ist kein voller Zylinder (Verrundung, Nut oder Halbschale?) – \
             bitte einen vollständigen Wellenmantel oder eine Bohrungswand wählen."));
    }

    let internal = match (text(p, "kind", "auto"), info.internal) {
        ("auto", Some(i)) => i,
        ("auto", None) => {
            return Err(invalid("kind",
                "Innen- oder Außengewinde ließ sich nicht eindeutig erkennen (dünne Wand?) – \
                 bitte die Gewindeart von Hand wählen."))
        }
        ("internal", Some(false)) | ("external", Some(true)) => {
            return Err(invalid("kind", &format!(
                "Die gewählte Fläche ist {} – die Gewindeart passt nicht dazu.",
                if info.internal == Some(true) { "eine Bohrungswand" } else { "ein Wellenmantel" }
            )))
        }
        ("internal", _) => true,
        ("external", _) => false,
        (other, _) => return Err(invalid("kind", &format!("unbekannte Gewindeart `{other}`"))),
    };

    let face_d = 2.0 * info.radius;
    let size = text(p, "size", "auto");
    let d = match size {
        "auto" => face_d,
        "custom" => num(p, "diameter", face_d),
        s => iso_size(s).ok_or_else(|| invalid("size", &format!("unbekannte Größe `{s}`")))?.0,
    };
    if d < 2.0 {
        return Err(invalid("diameter", "Gewinde unter Ø 2 mm lassen sich nicht sinnvoll drucken."));
    }
    if (d - face_d).abs() > 0.2 * face_d {
        return Err(invalid("size", &format!(
            "Ø {} mm passt nicht zur Fläche (Ø {} mm). Fläche mit Nennmaß modellieren oder „Aus Fläche“ wählen.",
            de(d), de(face_d)
        )));
    }
    let angle = flank_angle(p)?;
    let pitch = pitch_for(p, size, d, angle);
    let clearance = num(p, "clearance", 0.2);
    let length = num(p, "length", 0.0);
    let hand = text(p, "hand", "right");
    if hand != "right" && hand != "left" {
        return Err(invalid("hand", "Drehrichtung muss right oder left sein."));
    }
    if !(-0.3..=1.0).contains(&clearance) {
        return Err(invalid("clearance", "Spiel pro Seite zwischen −0,3 und 1,0 mm wählen."));
    }
    if pitch < 0.2 || pitch > d / 2.0 {
        return Err(invalid("pitch", &format!("Steigung {} mm passt nicht zu Ø {} mm (0,2 … d/2).", de(pitch), de(d))));
    }
    if length > 0.0 && length < pitch {
        return Err(invalid("length", "Die Gewindelänge muss mindestens eine Steigung betragen."));
    }
    if info.length < pitch {
        return Err(invalid("face", "Die Fläche ist kürzer als eine Steigung."));
    }

    let mut hints = Vec::new();
    // Gegenstück als Nennmaß angenommen (Spiel nur an einem Teil, siehe Hinweis)
    let overlap = check_overlap(pitch, angle, clearance, 0.0, "clearance", &mut hints)?;
    general_hints(&mut hints, pitch, angle, d);
    if (d - face_d).abs() > 0.01 {
        hints.push(format!("Die Fläche hatte Ø {} mm; sie wurde auf das Gewindemaß gebracht.", de(face_d)));
    }
    if !internal && clearance > 0.0 {
        hints.push("Spiel wurde am Bolzen abgezogen. Hat das Gegenstück ebenfalls Spiel, addiert es sich.".into());
    }

    let d_eff = if internal { d + 2.0 * clearance } else { d - 2.0 * clearance };
    let desig = designation(d_eff, pitch, angle);
    let spec = ThreadSpec {
        body: info.body.clone(),
        point: info.point,
        from: info.from_near,
        from_alt: Some(info.from_far),
        designation: desig.clone(),
        chamfer: flag(p, "chamfer", true),
        to_bottom: internal && length == 0.0 && flag(p, "to_bottom", true),
        length,
        hand: hand.to_string(),
        starts: p.get("starts").and_then(Value::as_f64).unwrap_or(1.0).round().clamp(1.0, 8.0) as i64,
        name: format!("Druckgewinde {}", desig.trim_start_matches("Custom ")),
    };
    control::progress(0.4, "Gewinde schneiden");
    let result = make_thread(&spec, &mut hints)?;

    Ok(json!({
        "summary": format!(
            "{} Ø {} × {} mm, {}°, Spiel {} mm/Seite → {} (Gewindetiefe {} mm, Überdeckung {} %)",
            if internal { "Innengewinde" } else { "Außengewinde" },
            de(d), de(pitch), de(angle), de(clearance), desig, de(flank_depth(pitch, angle)), overlap
        ),
        "internal": internal,
        "nominal_diameter": d,
        "thread_major_diameter": d_eff,
        "pitch": pitch,
        "flank_angle": angle,
        "flank_depth": flank_depth(pitch, angle),
        "clearance_per_side": clearance,
        "overlap_percent": overlap,
        "designation": desig,
        "thread": result,
        "hints": hints,
    }))
}

// ---------------------------------------------------------------- entry: calibration

/// Name des neu erzeugten Körpers aus der Antwort eines Feature-Befehls (Fallback: gewünschter Name).
fn created_body(v: &Value, wanted: &str) -> String {
    v.get("created_bodies")
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .and_then(Value::as_str)
        .unwrap_or(wanted)
        .to_string()
}

/// n Kerben am Außenrand über die volle Höhe – Markierung und Griff zugleich.
fn edge_notches(
    target: &str, label: &str, cx: f64, cy: f64, r_out: f64, h: f64, n: usize, start_deg: f64,
    step_deg: f64, dia: f64,
) -> Result<(), PluginError> {
    for k in 0..n {
        let a = (start_deg + step_deg * k as f64).to_radians();
        run("solid.cylinder", json!({
            "name": format!("{label} {}", k + 1), "operation": "cut", "targets": [target],
            "diameter": dia, "height": h + 2.0,
            "base": [cx + r_out * a.cos(), cy + r_out * a.sin(), -1.0],
        }))?;
    }
    Ok(())
}

fn calibration(p: &Value) -> Result<Value, PluginError> {
    let size = text(p, "size", "M10");
    let d = match size {
        "custom" => num(p, "diameter", 10.0),
        s => iso_size(s).ok_or_else(|| invalid("size", "unbekannte Größe"))?.0,
    };
    if d < 2.0 {
        return Err(invalid("diameter", "Gewinde unter Ø 2 mm lassen sich nicht sinnvoll drucken."));
    }
    let angle = flank_angle(p)?;
    let pitch = pitch_for(p, size, d, angle);
    if pitch < 0.2 || pitch > d / 2.0 {
        return Err(invalid("pitch", "Steigung passt nicht zum Durchmesser (0,2 … d/2)."));
    }
    let bolt_c = num(p, "bolt_clearance", 0.0);
    let clearances = [
        num(p, "clearance_1", 0.1),
        num(p, "clearance_2", 0.2),
        num(p, "clearance_3", 0.3),
    ];
    let mut hints = Vec::new();
    for (i, c) in clearances.iter().enumerate() {
        check_overlap(pitch, angle, *c, bolt_c, &format!("clearance_{}", i + 1), &mut hints).map_err(|e| {
            invalid(&format!("clearance_{}", i + 1), &format!(
                "Mutter {}: {} Für kleine Gewinde die Spielwerte der Testmuttern verringern.",
                i + 1, err_text(&e)
            ))
        })?;
    }
    general_hints(&mut hints, pitch, angle, d);

    let outer = (1.8 * d).max(d + 6.0);
    let head_h = (0.6 * d).max(4.0);
    let nut_h = (0.8 * d).max(5.0);
    let bolt_len = match num(p, "bolt_length", 0.0) {
        l if l > 0.0 => l,
        _ => (nut_h + 6.0 * pitch).max(12.0),
    };
    let x0 = num(p, "x", 0.0);
    let y0 = num(p, "y", 0.0);
    let r = d / 2.0;
    let tag = format!("M{}x{}", fmt(d), fmt(pitch));
    let preview = run("plugin.preview", json!({}))
        .ok()
        .and_then(|v| v.get("preview").and_then(Value::as_bool))
        .unwrap_or(false);
    let notch = (0.12 * outer).clamp(1.6, 3.0);

    // ---- Bolzen
    control::progress(0.05, "Bolzen");
    let head = run("solid.cylinder", json!({
        "name": format!("Kalibrier-Bolzen {tag} Kopf"), "body_name": format!("Kalibrier-Bolzen {tag}"),
        "operation": "new_body", "diameter": outer, "height": head_h, "base": [x0, y0, 0.0],
    }))?;
    let bolt = created_body(&head, &format!("Kalibrier-Bolzen {tag}"));
    edge_notches(&bolt, "Griffkerbe Kopf", x0, y0, outer / 2.0, head_h, 6, 0.0, 60.0, notch)?;
    run("solid.cylinder", json!({
        "name": format!("Kalibrier-Bolzen {tag} Schaft"), "operation": "join", "targets": [bolt],
        "diameter": d, "height": bolt_len, "base": [x0, y0, head_h],
    }))?;
    let bolt_desig = designation(d - 2.0 * bolt_c, pitch, angle);
    if !preview {
        control::progress(0.15, "Bolzengewinde");
        make_thread(&ThreadSpec {
            body: bolt.clone(),
            point: [x0 + r, y0, head_h + 0.7 * bolt_len],
            from: [x0 + r, y0, head_h + bolt_len],
            from_alt: None,
            designation: bolt_desig.clone(),
            chamfer: true,
            to_bottom: false,
            length: 0.0,
            hand: "right".into(),
            starts: 1,
            name: format!("Bolzengewinde {}", bolt_desig.trim_start_matches("Custom ")),
        }, &mut hints)?;
    }

    // ---- Testmuttern: Mutter n hat n Kerben am Rand
    let mut nuts = Vec::new();
    let step = (1.8 * notch / (outer / 2.0)).to_degrees();
    for (i, c) in clearances.iter().enumerate() {
        check_cancel()?;
        let n = i + 1;
        let cx = x0 + (n as f64) * (outer + 6.0);
        let wanted = format!("Testmutter {n} {tag} (Spiel {} mm)", fmt(*c));
        control::progress(0.25 + 0.25 * i as f32, &format!("Testmutter {n}"));
        let made = run("solid.cylinder", json!({
            "name": wanted, "body_name": wanted, "operation": "new_body",
            "diameter": outer, "height": nut_h, "base": [cx, y0, 0.0],
        }))?;
        let name = created_body(&made, &wanted);
        run("solid.cylinder", json!({
            "name": format!("{wanted} Bohrung"), "operation": "cut", "targets": [name],
            "diameter": d, "height": nut_h + 2.0, "base": [cx, y0, -1.0],
        }))?;
        edge_notches(&name, &format!("{wanted} Markierung"), cx, y0, outer / 2.0, nut_h, n, 90.0, step, notch)?;
        let desig = designation(d + 2.0 * c, pitch, angle);
        if !preview {
            make_thread(&ThreadSpec {
                body: name.clone(),
                point: [cx + r, y0, 0.5 * nut_h],
                from: [cx + r, y0, nut_h],
                from_alt: Some([cx + r, y0, 0.0]),
                designation: desig.clone(),
                chamfer: true,
                to_bottom: false,
                length: 0.0,
                hand: "right".into(),
                starts: 1,
                name: format!("Muttergewinde {}", desig.trim_start_matches("Custom ")),
            }, &mut hints)?;
        }
        nuts.push(json!({ "body": name, "marks": n, "clearance_per_side": c, "designation": desig }));
    }
    if !preview {
        let _ = run("view.fit", json!({}));
    }

    Ok(json!({
        "summary": format!(
            "Kalibrier-Teststück {tag}, {}° (Gewindetiefe {} mm): Bolzen + 3 Testmuttern mit {} / {} / {} mm Spiel",
            de(angle), de(flank_depth(pitch, angle)), de(clearances[0]), de(clearances[1]), de(clearances[2])
        ),
        "bolt": { "body": bolt, "designation": bolt_desig, "clearance_per_side": bolt_c },
        "nuts": nuts,
        "note": "Mutter n hat n Kerben am Rand. Stehend drucken, mit Material, Düse und Schichthöhe des späteren Teils. \
                 Nimm die Mutter mit dem kleinsten Spiel, die sich von Hand leicht aufdrehen lässt, und trage ihr Spiel \
                 bei „Druckgewinde auf Fläche“ ein – nur an einem der beiden Teile (üblich: Innengewinde), das andere mit 0.",
        "hints": hints,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formatting() {
        assert_eq!(fmt(10.5), "10.5");
        assert_eq!(fmt(8.0), "8");
        assert_eq!(fmt(-0.0), "0");
        assert_eq!(de(0.35), "0,35");
        assert_eq!(designation(10.4, 1.5, 90.0), "Custom 10.4x1.5x90");
    }

    #[test]
    fn depth() {
        assert!((flank_depth(1.5, 90.0) - 0.46875).abs() < 1e-9);
        assert!((flank_depth(1.0, 60.0) - 0.5413).abs() < 1e-3);
    }

    #[test]
    fn pitches() {
        assert_eq!(auto_pitch(10.0, 60.0), 1.5);
        assert_eq!(auto_pitch(10.0, 90.0), 2.25);
        assert_eq!(auto_pitch(8.0, 90.0), 2.0);
        assert_eq!(auto_pitch(3.0, 90.0), 0.75);
        assert_eq!(iso_size("M12"), Some((12.0, 1.75)));
        assert_eq!(iso_size("M7"), None);
    }

    #[test]
    fn span() {
        assert!((angular_span(0.0) - 2.0 * PI).abs() < 1e-6);
        assert!((angular_span(2.0 / PI) - PI).abs() < 1e-6);
    }

    #[test]
    fn overlap_guard() {
        let mut h = Vec::new();
        // M10x1.5 @90°: Tiefe 0.469 → 0.5 Spiel lässt nichts übrig
        assert!(check_overlap(1.5, 90.0, 0.5, 0.0, "c", &mut h).is_err());
        assert!(check_overlap(1.5, 90.0, 0.2, 0.0, "c", &mut h).is_ok());
    }
}
