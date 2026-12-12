//! A flat intensity profile of an intervals.icu workout_doc, for drawing a preview chart.
//! Levels are % of FTP; 0 means "no power target" (e.g. HR-only or free ride).

use serde::Serialize;
use serde_json::Value;

#[derive(Serialize, Debug, PartialEq)]
pub struct Seg {
    pub secs: f64,
    pub from: f64,
    pub to: f64,
}

/// Rough mid-points of the default intervals.icu power zones, in % FTP.
const ZONE_MID: [f64; 7] = [45.0, 65.0, 83.0, 98.0, 113.0, 135.0, 160.0];
/// Lap-press steps have no length; draw them at this width.
const OPEN_STEP_SECS: f64 = 300.0;

fn num(v: Option<&Value>) -> Option<f64> {
    match v? {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// A target like "60-70%" is a range to hold (drawn flat at its middle); only steps
/// marked `ramp` climb from start to end.
fn levels(step: &Value, ftp: Option<f64>) -> (f64, f64) {
    let (a, b) = target(step, ftp);
    if step.get("ramp").and_then(Value::as_bool) == Some(true) {
        (a, b)
    } else {
        let mid = (a + b) / 2.0;
        (mid, mid)
    }
}

fn target(step: &Value, ftp: Option<f64>) -> (f64, f64) {
    let pick = |o: &Value| {
        let v = num(o.get("value"));
        (num(o.get("start")).or(v), num(o.get("end")).or(v))
    };
    if let Some(p) = step.get("power").filter(|p| p.is_object()) {
        let units = p.get("units").and_then(Value::as_str).unwrap_or("").to_lowercase();
        let (a, b) = pick(p);
        if let (Some(a), Some(b)) = (a.or(b), b.or(a)) {
            match units.as_str() {
                "%ftp" => return (a, b),
                "power_zone" => {
                    let z = |x: f64| ZONE_MID[(x.round() as usize).clamp(1, 7) - 1];
                    return (z(a), z(b));
                }
                _ => {}
            }
        }
    }
    // Absolute watts (resolved `_power`, or a raw watt target) need the doc's FTP.
    if let Some(ftp) = ftp.filter(|f| *f > 0.0) {
        for key in ["_power", "power"] {
            if let Some(p) = step.get(key).filter(|p| p.is_object()) {
                let (a, b) = pick(p);
                if let (Some(a), Some(b)) = (a.or(b), b.or(a)) {
                    return (a / ftp * 100.0, b / ftp * 100.0);
                }
            }
        }
    }
    (0.0, 0.0)
}

fn walk(steps: &[Value], ftp: Option<f64>, out: &mut Vec<Seg>) {
    for step in steps {
        if let (Some(reps), Some(Value::Array(nested))) = (num(step.get("reps")), step.get("steps")) {
            for _ in 0..(reps as usize).min(50) {
                walk(nested, ftp, out);
            }
            continue;
        }
        let secs = num(step.get("duration")).unwrap_or(OPEN_STEP_SECS);
        if secs <= 0.0 {
            continue;
        }
        let (from, to) = levels(step, ftp);
        out.push(Seg { secs, from, to });
    }
}

pub fn profile(doc: &Value) -> Vec<Seg> {
    let mut out = Vec::new();
    if let Some(steps) = doc.get("steps").and_then(Value::as_array) {
        walk(steps, num(doc.get("ftp")), &mut out);
    }
    out
}

/// Planned duration in seconds: the doc's own figure, else the sum of fixed steps.
pub fn duration(doc: &Value, segs: &[Seg]) -> f64 {
    match num(doc.get("duration")) {
        Some(d) if d > 0.0 => d,
        _ => segs.iter().map(|s| s.secs).sum(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn expands_repeats_and_converts_watts() {
        let doc = json!({ "ftp": 250, "steps": [
            { "duration": 600, "ramp": true, "power": { "units": "%ftp", "start": 50, "end": 70 } },
            { "reps": 2, "steps": [
                { "duration": 60, "_power": { "value": 300 } },
                { "duration": 60, "hr": { "value": 2 } }
            ]},
            { "until_lap_press": true, "power": { "units": "power_zone", "value": 1 } }
        ]});
        let p = profile(&doc);
        assert_eq!(p.len(), 6);
        assert_eq!(p[0], Seg { secs: 600.0, from: 50.0, to: 70.0 });
        assert_eq!(p[1].from, 120.0);
        assert_eq!(p[2].from, 0.0);
        assert_eq!(p[5], Seg { secs: 300.0, from: 45.0, to: 45.0 });
        assert_eq!(duration(&doc, &p), 600.0 + 240.0 + 300.0);
    }

    #[test]
    fn range_without_ramp_is_flat_at_midpoint() {
        let doc = json!({ "steps": [
            { "duration": 1500, "power": { "units": "%ftp", "start": 76, "end": 85 } }
        ]});
        assert_eq!(profile(&doc)[0], Seg { secs: 1500.0, from: 80.5, to: 80.5 });
    }
}
