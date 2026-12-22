//! intervals.icu: fetch planned workouts (calendar events with a workout_doc).

use std::collections::HashSet;

use anyhow::{bail, Context, Result};
use time::Date;
use reqwest::{Client, StatusCode};
use serde_json::Value;

const EVENTS_URL: &str = "https://intervals.icu/api/v1/athlete/0/events";
const ACTIVITIES_URL: &str = "https://intervals.icu/api/v1/athlete/0/activities";

/// Ids of planned events that intervals.icu has matched to a completed activity
/// (`paired_event_id` on the activity) within the date range.
pub async fn fetch_completed_event_ids(
    client: &Client,
    api_key: &str,
    oldest: Date,
    newest: Date,
) -> Result<HashSet<i64>> {
    let oldest_s = oldest.to_string();
    let newest_s = newest.to_string();
    let data: Value = client
        .get(ACTIVITIES_URL)
        .query(&[("oldest", oldest_s.as_str()), ("newest", newest_s.as_str())])
        .basic_auth("API_KEY", Some(api_key))
        .send()
        .await
        .context("could not reach intervals.icu")?
        .error_for_status()
        .context("intervals.icu activities request failed")?
        .json()
        .await
        .context("intervals.icu returned invalid JSON")?;
    data.as_array()
        .map(|acts| {
            acts.iter()
                .filter_map(|a| a.get("paired_event_id").and_then(Value::as_i64))
                .collect()
        })
        .context("Invalid intervals.icu activity list")
}

pub struct CalendarWorkout {
    pub event_id: i64,
    pub name: String,
    pub description: String,
    pub activity_type: String,
    pub workout_doc: Value,
    pub start_date: String,
    /// intervals.icu planned training load, when it has computed one.
    pub load: Option<f64>,
}

fn str_or(v: Option<&Value>, fallback: &str) -> String {
    match v {
        Some(Value::String(s)) if !s.is_empty() => s.clone(),
        _ => fallback.to_string(),
    }
}

pub async fn fetch_calendar_workouts(
    client: &Client,
    api_key: &str,
    oldest: Date,
    newest: Date,
) -> Result<Vec<CalendarWorkout>> {
    let oldest_s = oldest.to_string();
    let newest_s = newest.to_string();
    let resp = client
        .get(EVENTS_URL)
        .query(&[
            ("category", "WORKOUT"),
            ("resolve", "true"),
            ("oldest", oldest_s.as_str()),
            ("newest", newest_s.as_str()),
        ])
        // intervals.icu personal API keys use basic auth with the literal user "API_KEY".
        .basic_auth("API_KEY", Some(api_key))
        .send()
        .await
        .context("could not reach intervals.icu")?;

    if matches!(resp.status(), StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) {
        bail!("intervals.icu rejected the API key (HTTP {})", resp.status());
    }
    let resp = resp.error_for_status().context("intervals.icu events request failed")?;
    let data: Value = resp.json().await.context("intervals.icu returned invalid JSON")?;
    parse_events(&data)
}

fn parse_events(data: &Value) -> Result<Vec<CalendarWorkout>> {
    let Some(events) = data.as_array() else {
        bail!("intervals.icu events response is not a list");
    };

    let mut out = Vec::new();
    for event in events {
        if event.get("category").and_then(Value::as_str) != Some("WORKOUT") {
            continue;
        }
        let Some(doc) = event.get("workout_doc").filter(|d| d.is_object()) else {
            continue;
        };
        let Some(event_id) = event.get("id").and_then(Value::as_i64) else {
            continue;
        };
        let start = str_or(event.get("start_date_local"), "");
        out.push(CalendarWorkout {
            event_id,
            name: str_or(event.get("name"), "Workout"),
            description: str_or(event.get("description"), ""),
            activity_type: str_or(event.get("type"), "Ride"),
            workout_doc: doc.clone(),
            start_date: start.chars().take(10).collect(),
            load: event.get("icu_training_load").and_then(Value::as_f64),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn keeps_only_structured_workouts() {
        let events = json!([
            { "id": 1, "category": "WORKOUT", "name": "Tempo", "type": "VirtualRide",
              "start_date_local": "2026-12-22T00:00:00", "workout_doc": { "steps": [] }, "icu_training_load": 80 },
            { "id": 2, "category": "WORKOUT", "name": "", "start_date_local": "2026-12-23T00:00:00", "workout_doc": {} },
            { "id": 3, "category": "NOTE", "workout_doc": {} },
            { "id": 4, "category": "WORKOUT", "workout_doc": null },
            { "category": "WORKOUT", "workout_doc": {} }
        ]);
        let found = parse_events(&events).unwrap();
        assert_eq!(found.iter().map(|w| w.event_id).collect::<Vec<_>>(), [1, 2]);
        assert_eq!((found[0].start_date.as_str(), found[0].load), ("2026-12-22", Some(80.0)));
        assert_eq!((found[1].name.as_str(), found[1].activity_type.as_str()), ("Workout", "Ride"));
        assert!(parse_events(&json!({ "error": "x" })).is_err());
    }
}
