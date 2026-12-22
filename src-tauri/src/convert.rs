//! intervals.icu `workout_doc` → iGPSPORT `EditCustomWorkOut` request body.
//!
//! Ported from intervalssync (MIT), `igpsport/workout.py`.

use serde_json::{json, Map, Value};
use uuid::Uuid;

fn num(v: Option<&Value>) -> Option<f64> {
    match v? {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        _ => None,
    }
}

/// Python-style truthiness.
fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
    }
}

fn truncate(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// (min, max) from start/end/value, filling a missing bound from the other.
fn range(start: Option<f64>, end: Option<f64>, value: Option<f64>, order: bool) -> Option<(i64, i64)> {
    let min = start.or(value);
    let max = end.or(value);
    let lo = min.or(max)? as i64;
    let hi = max.or(min)? as i64;
    Some(if order && lo > hi { (hi, lo) } else { (lo, hi) })
}

fn bounds(o: &Map<String, Value>) -> (Option<f64>, Option<f64>, Option<f64>) {
    (num(o.get("start")), num(o.get("end")), num(o.get("value")))
}

fn watts(lo: i64, hi: i64) -> Value {
    json!({ "unit": "PowerCustom", "value": 0, "minValue": lo, "maxValue": hi })
}

fn power_target(step: &Map<String, Value>) -> Option<Value> {
    // Absolute watts first: intervals.icu resolves every power target (%FTP, zones, ...)
    // against your current FTP in `_power` (events are fetched with resolve=true), so
    // intervals.icu stays the only place FTP matters. Re-send after an FTP change.
    if let Some(Value::Object(r)) = step.get("_power") {
        let (s, e, v) = bounds(r);
        if let Some((lo, hi)) = range(s, e, v, true) {
            return Some(watts(lo, hi));
        }
    }
    let Value::Object(p) = step.get("power")? else {
        return None;
    };
    let units = p.get("units").and_then(Value::as_str).unwrap_or("").to_lowercase();
    let (s, e, v) = bounds(p);
    let (lo, hi) = range(s, e, v, true)?;
    match units.as_str() {
        // Unresolved fallbacks. A zone number or anything else is never sent as watts.
        "w" => Some(watts(lo, hi)),
        "%ftp" => Some(json!({ "unit": "PercentOfFtp", "value": 0, "minValue": lo, "maxValue": hi })),
        _ => None,
    }
}

fn hr_custom(lo: i64, hi: i64) -> Value {
    json!({ "unit": "HeartRateCustom", "minValue": lo, "maxValue": hi })
}

/// Lowest number believed to be beats per minute when a target doesn't name its unit.
const MIN_BPM: i64 = 30;

fn hr_target(step: &Map<String, Value>) -> Option<Value> {
    if let Some(Value::Object(r)) = step.get("_hr") {
        let (s, e, v) = bounds(r);
        if let Some((lo, hi)) = range(s, e, v, true) {
            return Some(hr_custom(lo, hi));
        }
    }
    let Value::Object(h) = step.get("hr")? else {
        return None;
    };
    let units = h.get("units").and_then(Value::as_str).unwrap_or("").to_lowercase();
    let (s, e, v) = bounds(h);
    let (lo, hi) = range(s, e, v, true)?;
    // Unresolved fallbacks. A percentage or a range of zones is never sent as bpm.
    match units.as_str() {
        // A bare 1–5 is an HR zone number.
        "" | "hr_zone" if lo == hi && (1..=5).contains(&lo) => Some(json!({ "unit": "HeartRate", "value": lo })),
        "" | "bpm" if lo >= MIN_BPM => Some(hr_custom(lo, hi)),
        _ => None,
    }
}

/// Steps planned with a power or HR target that can't be expressed on iGPSPORT, usually
/// because intervals.icu has no FTP or threshold HR to resolve it with. They're sent
/// without a target.
pub fn missing_targets(doc: &Value) -> usize {
    fn go(steps: Option<&Value>) -> usize {
        steps
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_object)
            .map(|s| {
                let planned = truthy(s.get("power")) || truthy(s.get("hr"));
                let missing = planned && power_target(s).or_else(|| hr_target(s)).is_none();
                missing as usize + go(s.get("steps"))
            })
            .sum()
    }
    go(doc.get("steps"))
}

fn cadence_target(step: &Map<String, Value>) -> Option<Value> {
    let Value::Object(c) = step.get("cadence")? else {
        return None;
    };
    let (s, e, v) = bounds(c);
    let (lo, hi) = range(s, e, v, true)?;
    Some(json!({ "unit": "Cadence", "value": 0, "minValue": lo, "maxValue": hi }))
}

fn step_name(step: &Map<String, Value>, index: usize) -> String {
    let text = match step.get("text") {
        Some(Value::String(t)) => t.trim().to_string(),
        None | Some(Value::Null) => String::new(),
        Some(other) => other.to_string(),
    };
    if text.is_empty() {
        format!("Step {index}")
    } else {
        truncate(&text, 64)
    }
}

fn intensity_class(step: &Map<String, Value>) -> &'static str {
    let intensity = step.get("intensity").and_then(Value::as_str).unwrap_or("").to_lowercase();
    if truthy(step.get("warmup")) || intensity == "warmup" {
        "WarmUp"
    } else if truthy(step.get("cooldown")) || intensity == "cooldown" {
        "CoolDown"
    } else if intensity == "rest" || intensity == "recovery" {
        "Rest"
    } else {
        "Active"
    }
}

/// Why a workout can't be sent.
#[derive(Debug, PartialEq)]
pub enum Unsendable {
    NoSteps,
    /// A step iGPSPORT can't be given. Sending the rest would silently change the workout.
    Step(String),
}

impl std::fmt::Display for Unsendable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoSteps => write!(f, "no structured steps (add steps in intervals.icu)"),
            Self::Step(problem) => write!(f, "{problem}"),
        }
    }
}

/// Whether a step without a duration still asks for some riding (as opposed to a bare note).
fn has_work(s: &Map<String, Value>) -> bool {
    ["distance", "power", "_power", "hr", "_hr", "pace", "_pace", "cadence", "freeride", "steps"]
        .iter()
        .any(|k| truthy(s.get(*k)))
}

/// One intervals.icu step → iGPSPORT steps (usually one; a ramp becomes several).
fn map_step(step: &Value, index: usize) -> Result<Vec<Value>, Unsendable> {
    let Some(s) = step.as_object() else {
        return Ok(vec![]);
    };

    if truthy(s.get("reps")) {
        if let Some(Value::Array(nested)) = s.get("steps") {
            if !nested.is_empty() {
                let children = map_steps(nested)?;
                if children.is_empty() {
                    return Ok(vec![]);
                }
                let reps = num(s.get("reps")).unwrap_or(1.0) as i64;
                return Ok(vec![json!({
                    "type": "Repetition",
                    "name": step_name(s, index),
                    "uuid": Uuid::new_v4().to_string(),
                    "intensityClass": "Active",
                    "openDuration": "false",
                    "length": { "unit": "Repetition", "value": reps },
                    "steps": children,
                })]);
            }
        }
    }

    let open = truthy(s.get("until_lap_press"));
    let mut out = Map::new();
    out.insert("type".into(), json!("Step"));
    out.insert("name".into(), json!(step_name(s, index)));
    out.insert("uuid".into(), json!(Uuid::new_v4().to_string()));
    out.insert("intensityClass".into(), json!(intensity_class(s)));
    out.insert("openDuration".into(), json!(if open { "true" } else { "false" }));

    let duration = if open {
        None
    } else {
        let Some(d) = num(s.get("duration")).filter(|d| *d >= 1.0) else {
            if !has_work(s) {
                return Ok(vec![]);
            }
            let name = step_name(s, index);
            return Err(Unsendable::Step(if truthy(s.get("distance")) {
                format!("“{name}” is set by distance. Give it a time in intervals.icu")
            } else {
                format!("“{name}” has no duration. Set one in intervals.icu")
            }));
        };
        out.insert("length".into(), json!({ "unit": "Second", "value": d as i64 }));
        Some(d)
    };

    // iGPSPORT takes cadence only as a second target next to a power/HR one; a field
    // named `cadenceTarget` is silently dropped.
    if let Some(t) = power_target(s).or_else(|| hr_target(s)) {
        out.insert("intensityTarget".into(), t);
        if let Some(c) = cadence_target(s) {
            out.insert("secondaryIntensityTarget".into(), c);
        }
    }

    if let (Some(d), true) = (duration, truthy(s.get("ramp"))) {
        if let Some(stairs) = staircase(&out, s, d) {
            return Ok(stairs);
        }
    }
    Ok(vec![Value::Object(out)])
}

fn map_steps(steps: &[Value]) -> Result<Vec<Value>, Unsendable> {
    let mut out = Vec::new();
    for (i, s) in steps.iter().enumerate() {
        out.extend(map_step(s, i + 1)?);
    }
    Ok(out)
}

/// Longest ramp split: keeps workouts well under device step limits.
const MAX_RAMP_STEPS: i64 = 8;
/// Target length of one stair.
const RAMP_STEP_SECS: f64 = 180.0;

/// Ramp start/end and whether they're watts (else %FTP), preferring intervals.icu's
/// resolved watts like `power_target` does.
fn ramp_bounds(s: &Map<String, Value>) -> Option<(f64, f64, bool)> {
    if let Some(Value::Object(r)) = s.get("_power") {
        if let (Some(a), Some(b)) = (num(r.get("start")), num(r.get("end"))) {
            return Some((a, b, true));
        }
    }
    let Value::Object(p) = s.get("power")? else {
        return None;
    };
    let (a, b) = (num(p.get("start"))?, num(p.get("end"))?);
    match p.get("units").and_then(Value::as_str).unwrap_or("").to_lowercase().as_str() {
        "w" => Some((a, b, true)),
        "%ftp" => Some((a, b, false)),
        _ => None,
    }
}

/// iGPSPORT steps have one fixed target, so a ramp becomes a staircase of short steps
/// (about 3 min each, 2–8 of them), each targeting its slice of the ramp.
fn staircase(base: &Map<String, Value>, s: &Map<String, Value>, duration: f64) -> Option<Vec<Value>> {
    let (a, b, is_watts) = ramp_bounds(s)?;
    let total = duration as i64;
    if total < 120 || a == b {
        return None;
    }
    let n = ((duration / RAMP_STEP_SECS).round() as i64).clamp(2, MAX_RAMP_STEPS);
    let name = base.get("name").and_then(Value::as_str).unwrap_or("Ramp").to_string();
    let at = |k: i64| a + (b - a) * k as f64 / n as f64;
    Some(
        (0..n)
            .map(|i| {
                let secs = total / n + if i == n - 1 { total % n } else { 0 };
                let (x, y) = (at(i), at(i + 1));
                let (lo, hi) = (x.min(y).round() as i64, x.max(y).round() as i64);
                let mut st = base.clone();
                st.insert("uuid".into(), json!(Uuid::new_v4().to_string()));
                st.insert("name".into(), json!(truncate(&format!("{name} {}/{n}", i + 1), 64)));
                st.insert("length".into(), json!({ "unit": "Second", "value": secs }));
                let target = if is_watts {
                    watts(lo, hi)
                } else {
                    json!({ "unit": "PercentOfFtp", "value": 0, "minValue": lo, "maxValue": hi })
                };
                st.insert("intensityTarget".into(), target);
                Value::Object(st)
            })
            .collect(),
    )
}

fn walk(steps: &[Value], repeat: i64, total: &mut i64) {
    for step in steps {
        if step.get("type").and_then(Value::as_str) == Some("Repetition") {
            let reps = step.pointer("/length/value").and_then(Value::as_i64).unwrap_or(1);
            let nested = step.get("steps").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
            walk(nested, repeat * reps, total);
        } else if step.get("openDuration").and_then(Value::as_str) != Some("true")
            && step.pointer("/length/unit").and_then(Value::as_str) == Some("Second")
        {
            *total += step.pointer("/length/value").and_then(Value::as_i64).unwrap_or(0) * repeat;
        }
    }
}

fn total_time(structure: &[Value], doc: &Value) -> i64 {
    if let Some(d) = doc.get("duration").and_then(Value::as_f64) {
        if d > 0.0 {
            return d as i64;
        }
    }
    let mut total = 0;
    walk(structure, 1, &mut total);
    total
}

/// (steps, steps with a main target, steps with a second target) in a structure,
/// counting each step once (repeats not expanded). Used to verify read-backs.
#[derive(Debug, PartialEq, Default, Clone, Copy)]
pub struct Counts {
    pub steps: usize,
    pub main: usize,
    pub second: usize,
}

pub fn counts(structure: &Value) -> Counts {
    fn go(steps: &[Value], c: &mut Counts) {
        for st in steps {
            if let Some(nested) = st.get("steps").and_then(Value::as_array).filter(|n| !n.is_empty()) {
                go(nested, c);
                continue;
            }
            c.steps += 1;
            let has = |k: &str| st.get(k).is_some_and(|t| t.is_object() && t.get("unit").is_some());
            c.main += has("intensityTarget") as usize;
            c.second += has("secondaryIntensityTarget") as usize;
        }
    }
    let mut c = Counts::default();
    if let Some(steps) = structure.as_array() {
        go(steps, &mut c);
    }
    c
}

fn same_value(a: &Value, b: &Value) -> bool {
    match (num(Some(a)), num(Some(b))) {
        (Some(a), Some(b)) => (a - b).abs() < 0.5,
        _ => match (a.as_str(), b.as_str()) {
            (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
            _ => a == b,
        },
    }
}

/// What iGPSPORT stored differently from the steps we sent, if anything. A field its
/// read-back leaves out can't be compared and is not a difference.
pub fn difference(sent: &Value, stored: &Value) -> Option<String> {
    fn go(sent: &[Value], stored: &[Value]) -> Option<String> {
        if sent.len() != stored.len() {
            return Some("the steps are grouped differently".into());
        }
        sent.iter().zip(stored).find_map(|(a, b)| {
            let name = a.get("name").and_then(Value::as_str).unwrap_or("a step");
            for (part, label) in [
                ("length", "length"),
                ("intensityTarget", "target"),
                ("secondaryIntensityTarget", "cadence"),
            ] {
                let Some(want) = a.get(part).and_then(Value::as_object) else {
                    continue;
                };
                for (key, v) in want {
                    // Next to a range, `value` is only a placeholder.
                    if key == "value" && want.contains_key("minValue") {
                        continue;
                    }
                    let got = b.get(part).and_then(|p| p.get(key)).filter(|g| !g.is_null());
                    if let Some(got) = got.filter(|g| !same_value(v, g)) {
                        return Some(format!("“{name}” has a different {label}: {key} {got}, sent {v}"));
                    }
                }
            }
            let nested = |s: &Value| s.get("steps").and_then(Value::as_array).cloned().unwrap_or_default();
            go(&nested(a), &nested(b))
        })
    }

    let (want, got) = (counts(sent), counts(stored));
    if want != got {
        return Some(format!(
            "it has {} steps / {} power-HR / {} cadence, sent {} / {} / {}",
            got.steps, got.main, got.second, want.steps, want.main, want.second
        ));
    }
    go(sent.as_array()?, stored.as_array()?)
}

/// Build the EditCustomWorkOut body, or say why the workout can't be sent as planned.
pub fn icu_workout_to_igps(
    name: &str,
    description: &str,
    doc: &Value,
    existing_workout_id: Option<i64>,
) -> Result<Value, Unsendable> {
    let raw = doc.get("steps").and_then(Value::as_array).ok_or(Unsendable::NoSteps)?;
    let structure = map_steps(raw)?;
    if structure.is_empty() {
        return Err(Unsendable::NoSteps);
    }

    let doc_desc = match doc.get("description").and_then(Value::as_str) {
        Some(d) if !d.is_empty() => d,
        _ => description,
    };

    let mut data = json!({
        "title": truncate(name, 64),
        "description": truncate(doc_desc, 500),
        "totalTime": total_time(&structure, doc),
        "workoutType": "bike",
        "sportBigType": 1,
        "allowDeletion": true,
        "structure": structure,
    });
    if let Some(id) = existing_workout_id {
        data["id"] = json!(id.to_string());
    }
    Ok(json!({ "data": data }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_intervals_and_ftp_targets() {
        let doc = json!({
            "steps": [
                { "warmup": true, "duration": 600, "power": { "units": "%ftp", "start": 50, "end": 70 } },
                { "reps": 3, "text": "Main set", "steps": [
                    { "duration": 300, "power": { "units": "%ftp", "value": 105 }, "cadence": { "value": 95 } },
                    { "duration": 120, "intensity": "recovery", "hr": { "value": 2 } }
                ]},
                { "cooldown": true, "until_lap_press": true }
            ]
        });
        let body = icu_workout_to_igps("Threshold", "", &doc, None).unwrap();
        let d = &body["data"];
        assert_eq!(d["totalTime"], 600 + 3 * (300 + 120));
        let s = d["structure"].as_array().unwrap();
        assert_eq!(s[0]["intensityClass"], "WarmUp");
        assert_eq!(s[0]["intensityTarget"]["unit"], "PercentOfFtp");
        assert_eq!(s[1]["type"], "Repetition");
        assert_eq!(s[1]["length"]["value"], 3);
        assert_eq!(s[1]["steps"][0]["secondaryIntensityTarget"]["minValue"], 95);
        assert_eq!(s[1]["steps"][1]["intensityTarget"]["unit"], "HeartRate");
        assert_eq!(s[1]["steps"][1]["intensityClass"], "Rest");
        assert_eq!(s[2]["openDuration"], "true");
        assert!(s[2].get("length").is_none());
        assert!(d.get("id").is_none());
    }

    #[test]
    fn resolved_watts_win_and_existing_id_is_kept() {
        let doc = json!({ "duration": 1234, "steps": [
            { "duration": 60, "power": { "units": "%ftp", "start": 76, "end": 85 }, "_power": { "start": 209, "end": 234 } }
        ]});
        let body = icu_workout_to_igps("x", "", &doc, Some(42)).unwrap();
        let t = &body["data"]["structure"][0]["intensityTarget"];
        assert_eq!(*t, json!({ "unit": "PowerCustom", "value": 0, "minValue": 209, "maxValue": 234 }));
        assert_eq!(body["data"]["totalTime"], 1234);
        assert_eq!(body["data"]["id"], "42");
    }

    #[test]
    fn ftp_percent_is_the_fallback_without_resolved_watts() {
        let doc = json!({ "steps": [
            { "duration": 60, "power": { "units": "%ftp", "start": 76, "end": 85 } }
        ]});
        let body = icu_workout_to_igps("x", "", &doc, None).unwrap();
        let t = &body["data"]["structure"][0]["intensityTarget"];
        assert_eq!(*t, json!({ "unit": "PercentOfFtp", "value": 0, "minValue": 76, "maxValue": 85 }));
    }

    /// Steps shaped like the real "Темп 2×25" workout (2026-12-03): every step has a
    /// power target and a cadence target, as a single value or a range.
    #[test]
    fn power_and_cadence_are_both_sent() {
        let doc = json!({ "ftp": 275, "steps": [
            { "duration": 900, "warmup": true,
              "power": { "start": 50, "end": 70, "units": "%ftp" }, "_power": { "start": 138, "end": 193 },
              "cadence": { "value": 90, "units": "rpm" } },
            { "duration": 1500,
              "power": { "start": 76, "end": 85, "units": "%ftp" }, "_power": { "start": 209, "end": 234 },
              "cadence": { "start": 85, "end": 90, "units": "rpm" } },
            { "duration": 600, "power": { "value": 60, "units": "%ftp" },
              "cadence": { "start": 95, "end": 85, "units": "rpm" } },
            { "duration": 600, "cooldown": true, "power": { "value": 50, "units": "%ftp" } }
        ]});
        let body = icu_workout_to_igps("Темп 2×25", "", &doc, None).unwrap();
        let s = &body["data"]["structure"];

        assert_eq!(s[0]["intensityTarget"], json!({ "unit": "PowerCustom", "value": 0, "minValue": 138, "maxValue": 193 }));
        assert_eq!(s[0]["secondaryIntensityTarget"], json!({ "unit": "Cadence", "value": 0, "minValue": 90, "maxValue": 90 }));

        assert_eq!(s[1]["intensityTarget"], json!({ "unit": "PowerCustom", "value": 0, "minValue": 209, "maxValue": 234 }));
        assert_eq!(s[1]["secondaryIntensityTarget"], json!({ "unit": "Cadence", "value": 0, "minValue": 85, "maxValue": 90 }));

        assert_eq!(s[2]["intensityTarget"], json!({ "unit": "PercentOfFtp", "value": 0, "minValue": 60, "maxValue": 60 }));
        assert_eq!(s[2]["secondaryIntensityTarget"], json!({ "unit": "Cadence", "value": 0, "minValue": 85, "maxValue": 95 }));

        // No cadence in the plan → no cadence target, power still there.
        assert!(s[3].get("secondaryIntensityTarget").is_none());
        assert_eq!(s[3]["intensityTarget"]["minValue"], 50);
        assert!(s[0].get("cadenceTarget").is_none());

        assert_eq!(counts(s), Counts { steps: 4, main: 4, second: 3 });
    }

    #[test]
    fn cadence_alone_is_not_sent() {
        let doc = json!({ "steps": [
            { "duration": 600, "cadence": { "value": 90, "units": "rpm" } }
        ]});
        let body = icu_workout_to_igps("x", "", &doc, None).unwrap();
        let st = &body["data"]["structure"][0];
        assert!(st.get("intensityTarget").is_none());
        assert!(st.get("secondaryIntensityTarget").is_none());
    }

    /// "15m ramp 50-70%" (the Dec 5 long ride's warm-up) → 5 × 3 min stairs.
    #[test]
    fn ramp_becomes_a_staircase() {
        let doc = json!({ "steps": [
            { "duration": 900, "warmup": true, "ramp": true,
              "power": { "start": 50, "end": 70, "units": "%ftp" }, "_power": { "start": 138, "end": 193 },
              "cadence": { "value": 90, "units": "rpm" } },
            { "duration": 6300, "power": { "start": 60, "end": 70, "units": "%ftp" }, "_power": { "start": 165, "end": 193 } }
        ]});
        let body = icu_workout_to_igps("Long Z2", "", &doc, None).unwrap();
        let s = body["data"]["structure"].as_array().unwrap();
        assert_eq!(s.len(), 6);
        let watts: Vec<(i64, i64)> = s[..5]
            .iter()
            .map(|st| (st["intensityTarget"]["minValue"].as_i64().unwrap(), st["intensityTarget"]["maxValue"].as_i64().unwrap()))
            .collect();
        assert_eq!(watts, vec![(138, 149), (149, 160), (160, 171), (171, 182), (182, 193)]);
        for st in &s[..5] {
            assert_eq!(st["length"]["value"], 180);
            assert_eq!(st["intensityClass"], "WarmUp");
            assert_eq!(st["secondaryIntensityTarget"]["minValue"], 90);
        }
        assert_eq!(s[0]["name"], "Step 1 1/5");
        assert_eq!(body["data"]["totalTime"], 7200);
        // Uuids stay unique per stair.
        assert_ne!(s[0]["uuid"], s[1]["uuid"]);
    }

    #[test]
    fn ramp_down_and_odd_lengths() {
        let doc = json!({ "steps": [
            { "duration": 610, "ramp": true, "power": { "start": 70, "end": 50, "units": "%ftp" } }
        ]});
        let body = icu_workout_to_igps("x", "", &doc, None).unwrap();
        let s = body["data"]["structure"].as_array().unwrap();
        assert_eq!(s.len(), 3);
        assert_eq!(s[0]["intensityTarget"], json!({ "unit": "PercentOfFtp", "value": 0, "minValue": 63, "maxValue": 70 }));
        assert_eq!(s[2]["intensityTarget"], json!({ "unit": "PercentOfFtp", "value": 0, "minValue": 50, "maxValue": 57 }));
        let secs: i64 = s.iter().map(|st| st["length"]["value"].as_i64().unwrap()).sum();
        assert_eq!(secs, 610);
    }

    #[test]
    fn zone_targets_fall_back_to_resolved_watts() {
        let doc = json!({ "steps": [
            { "duration": 60, "power": { "units": "power_zone", "value": 2 }, "_power": { "start": 300, "end": 250 } },
            { "duration": 60, "power": { "units": "power_zone", "value": 2 } }
        ]});
        let body = icu_workout_to_igps("x", "", &doc, None).unwrap();
        let s = &body["data"]["structure"];
        assert_eq!(s[0]["intensityTarget"]["unit"], "PowerCustom");
        assert_eq!(s[0]["intensityTarget"]["minValue"], 250);
        assert_eq!(s[0]["intensityTarget"]["maxValue"], 300);
        // A zone number is never sent as watts.
        assert!(s[1].get("intensityTarget").is_none());
    }

    #[test]
    fn no_steps_is_reported() {
        for doc in [json!({}), json!({ "steps": [] }), json!({ "steps": [{ "text": "Just a note" }] })] {
            assert_eq!(icu_workout_to_igps("x", "", &doc, None), Err(Unsendable::NoSteps));
        }
    }

    fn hr_of(step: Value) -> Option<Value> {
        hr_target(step.as_object().unwrap())
    }

    #[test]
    fn heart_rate_units_are_respected() {
        let bpm = |lo: i64, hi: i64| Some(json!({ "unit": "HeartRateCustom", "minValue": lo, "maxValue": hi }));
        let zone = |z: i64| Some(json!({ "unit": "HeartRate", "value": z }));
        for (hr, want) in [
            (json!({ "units": "bpm", "start": 150, "end": 140 }), bpm(140, 150)),
            (json!({ "value": 145 }), bpm(145, 145)),
            (json!({ "units": "hr_zone", "value": 3 }), zone(3)),
            (json!({ "units": "hr_zone", "start": 2, "end": 2 }), zone(2)),
            // Percentages and zone ranges must never turn into bpm.
            (json!({ "units": "hr_zone", "start": 2, "end": 3 }), None),
            (json!({ "units": "%lthr", "start": 80, "end": 90 }), None),
            (json!({ "units": "%hr", "value": 75 }), None),
            (json!({ "start": 2, "end": 3 }), None),
        ] {
            assert_eq!(hr_of(json!({ "hr": hr })), want, "{hr}");
        }
        // Resolved bpm wins whatever the unit.
        let resolved = json!({ "hr": { "units": "%lthr", "start": 80, "end": 90 }, "_hr": { "start": 136, "end": 153 } });
        assert_eq!(hr_of(resolved), bpm(136, 153));
    }

    #[test]
    fn unresolved_targets_are_counted() {
        let doc = json!({ "steps": [
            { "duration": 60, "hr": { "units": "%lthr", "value": 80 } },
            { "duration": 60 },
            { "reps": 2, "steps": [
                { "duration": 60, "power": { "units": "power_zone", "value": 2 } },
                { "duration": 60, "power": { "units": "%ftp", "value": 60 } }
            ]}
        ]});
        assert_eq!(missing_targets(&doc), 2);
    }

    #[test]
    fn steps_without_a_duration_block_the_workout() {
        let ok = json!({ "duration": 600, "power": { "units": "%ftp", "value": 60 } });
        for bad in [
            json!({ "text": "5 km hard", "distance": 5000 }),
            json!({ "duration": 0, "power": { "units": "%ftp", "value": 90 } }),
            json!({ "steps": [{ "duration": 60 }] }),
            json!({ "reps": 3, "steps": [{ "distance": 1000 }] }),
        ] {
            let doc = json!({ "steps": [ok, bad, ok] });
            assert!(matches!(icu_workout_to_igps("x", "", &doc, None), Err(Unsendable::Step(_))), "{bad}");
        }
        // Distance steps that also have a time, and bare notes, are fine.
        let doc = json!({ "steps": [ok, { "distance": 5000, "duration": 480 }, { "text": "Eat" }] });
        let body = icu_workout_to_igps("x", "", &doc, None).unwrap();
        assert_eq!(body["data"]["structure"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn read_back_differences_are_found() {
        let doc = json!({ "steps": [{ "reps": 3, "steps": [
            { "duration": 300, "_power": { "start": 200, "end": 220 }, "cadence": { "value": 90 } }
        ]}]});
        let sent = icu_workout_to_igps("x", "", &doc, None).unwrap()["data"]["structure"].clone();
        assert_eq!(difference(&sent, &sent), None);

        // Formatting, placeholders and fields left out don't count.
        let mut same = sent.clone();
        same[0]["steps"][0]["length"]["value"] = json!("300");
        same[0]["steps"][0]["intensityTarget"]["value"] = json!(210);
        same[0]["steps"][0]["intensityTarget"]["maxValue"] = Value::Null;
        assert_eq!(difference(&sent, &same), None);

        for (path, value) in [
            ("/0/length/value", json!(2)),
            ("/0/steps/0/length/value", json!(30)),
            ("/0/steps/0/intensityTarget/minValue", json!(100)),
            ("/0/steps/0/intensityTarget/unit", json!("PercentOfFtp")),
            ("/0/steps/0/secondaryIntensityTarget/maxValue", json!(60)),
            ("/0/steps/0/intensityTarget", Value::Null),
        ] {
            let mut other = sent.clone();
            *other.pointer_mut(path).unwrap() = value;
            assert!(difference(&sent, &other).is_some(), "{path}");
        }
    }
}
