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

fn hr_custom(lo: f64, hi: f64) -> Value {
    json!({ "unit": "HeartRateCustom", "minValue": lo as i64, "maxValue": hi as i64 })
}

fn hr_target(step: &Map<String, Value>) -> Option<Value> {
    if let Some(Value::Object(r)) = step.get("_hr") {
        let (s, e, v) = bounds(r);
        if let (Some(lo), Some(hi)) = (s.or(v), e.or(v)) {
            return Some(hr_custom(lo, hi));
        }
    }
    let Value::Object(h) = step.get("hr")? else {
        return None;
    };
    let (s, e, v) = bounds(h);
    if let (Some(lo), Some(hi)) = (s, e) {
        return Some(hr_custom(lo, hi));
    }
    let v = v?;
    if (1.0..=5.0).contains(&v) && v.fract() == 0.0 {
        // A bare 1–5 is an HR zone number.
        Some(json!({ "unit": "HeartRate", "value": v as i64 }))
    } else {
        Some(hr_custom(v, v))
    }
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

/// One intervals.icu step → iGPSPORT steps (usually one; a ramp becomes several).
fn map_step(step: &Value, index: usize) -> Vec<Value> {
    let Some(s) = step.as_object() else {
        return vec![];
    };

    if truthy(s.get("reps")) {
        if let Some(Value::Array(nested)) = s.get("steps") {
            if !nested.is_empty() {
                let children: Vec<Value> = nested
                    .iter()
                    .enumerate()
                    .flat_map(|(i, c)| map_step(c, i + 1))
                    .collect();
                if children.is_empty() {
                    return vec![];
                }
                let reps = num(s.get("reps")).unwrap_or(1.0) as i64;
                return vec![json!({
                    "type": "Repetition",
                    "name": step_name(s, index),
                    "uuid": Uuid::new_v4().to_string(),
                    "intensityClass": "Active",
                    "openDuration": "false",
                    "length": { "unit": "Repetition", "value": reps },
                    "steps": children,
                })];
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
        let Some(d) = num(s.get("duration")) else {
            return vec![];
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
            return stairs;
        }
    }
    vec![Value::Object(out)]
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

/// Build the EditCustomWorkOut body, or None when the workout has no usable steps.
pub fn icu_workout_to_igps(
    name: &str,
    description: &str,
    doc: &Value,
    existing_workout_id: Option<i64>,
) -> Option<Value> {
    let raw = doc.get("steps").and_then(Value::as_array).filter(|a| !a.is_empty())?;
    let structure: Vec<Value> = raw
        .iter()
        .enumerate()
        .flat_map(|(i, s)| map_step(s, i + 1))
        .collect();
    if structure.is_empty() {
        return None;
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
    Some(json!({ "data": data }))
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
    fn no_steps_is_none() {
        assert!(icu_workout_to_igps("x", "", &json!({ "steps": [] }), None).is_none());
        assert!(icu_workout_to_igps("x", "", &json!({}), None).is_none());
    }
}
