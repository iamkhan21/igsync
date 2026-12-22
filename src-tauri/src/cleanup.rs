use crate::{
    err, named_fingerprint, parse_date, prepare, send::payload, store, CalendarWorkout, Ctx, Naming, Preferences,
    CYCLING_TYPES, EXCLUSIVE,
};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use time::{Date, Duration, OffsetDateTime};

#[derive(Serialize, Deserialize, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    event: String,
    id: String,
    date: String,
    title: String,
    completed: bool,
    revision: String,
}

fn eligible(p: Preferences, date: Date, today: Date, completed: bool) -> bool {
    let age = (today - date).whole_days();
    (0..=90).contains(&age)
        && age >= i64::from(p.days)
        && if completed {
            p.completed
        } else {
            p.missed && age > 0
        }
}

// Reconstruct the title last sent, even after a change of naming preferences.
// Skip legacy uploads without a fingerprint and subsequently edited plans.
pub fn original_title(w: &CalendarWorkout, sent: &str) -> Option<String> {
    use Naming::*;
    [Original, Date, Weekday, DateWeekday, Duration, DateDuration]
        .into_iter()
        .find(|style| named_fingerprint(w, *style) == sent)
        .map(|style| style.title(w))
}

fn candidate(ctx: &Ctx, w: &CalendarWorkout, today: Date, p: Preferences) -> Option<Candidate> {
    let completed = ctx.completed.contains(&w.event_id);
    if !CYCLING_TYPES.contains(&w.activity_type.as_str())
        || !eligible(p, parse_date(&w.start_date).ok()?, today, completed)
    {
        return None;
    }
    let event = w.event_id.to_string();
    let id = *ctx.settings.uploaded.get(&event)?;
    if id <= 0
        || !ctx.live_ids.contains(&id)
        || ctx
            .settings
            .uploaded
            .values()
            .filter(|&&other| other == id)
            .count()
            != 1
    {
        return None;
    }
    let title = original_title(w, ctx.settings.sent.get(&event)?)?;
    Some(Candidate {
        event,
        id: id.to_string(),
        date: w.start_date.clone(),
        title,
        completed,
        revision: String::new(),
    })
}

pub fn snapshot(id: i64, detail: &serde_json::Value) -> String {
    let data = payload(detail);
    crate::fingerprint_text(
        &serde_json::json!([id, data["title"], data["description"], data["structure"]]).to_string(),
    )
}

fn matches_remote(detail: &serde_json::Value, row: &Candidate) -> bool {
    let data = payload(detail);
    let id = data.get("workoutId").or_else(|| data.get("id"));
    id.is_none_or(|v| {
        v.as_str() == Some(row.id.as_str()) || v.as_i64().is_some_and(|n| n.to_string() == row.id)
    }) && data["title"].as_str() == Some(row.title.as_str())
        && data["allowDeletion"] != false
        && data["structure"].as_array().is_some_and(|s| !s.is_empty())
}

enum Action {
    Review,
    Remove(Vec<Candidate>),
    Startup,
}

async fn run(app: AppHandle, action: Action) -> Result<Vec<Candidate>> {
    let _guard = EXCLUSIVE
        .try_lock()
        .context("Another operation is in progress")?;
    let settings = store::load(&app)?;
    let p = settings.preferences;
    if matches!(action, Action::Startup) && !p.automatic {
        return Ok(vec![]);
    }
    p.validate()?;
    if settings.uploaded.is_empty() {
        return Ok(vec![]);
    }
    let today = OffsetDateTime::now_local()?.date();
    let oldest = today - Duration::days(90);
    let mut ctx = prepare(&app, &oldest.to_string(), &today.to_string()).await?;
    let mut result = Vec::new();
    for w in &ctx.calendar {
        let Some(mut row) = candidate(&ctx, w, today, p) else {
            continue;
        };
        if let Action::Remove(selected) = &action {
            if !selected
                .iter()
                .any(|s| s.id == row.id && s.event == row.event)
            {
                continue;
            }
        }
        let id = row.id.parse::<i64>()?;
        let verified = ctx.settings.verified.get(&row.event);
        // Old uploads have no read-back snapshot. Require manual review for those.
        if matches!(action, Action::Startup) && verified.is_none() {
            continue;
        }
        let Some(detail) = ctx.igp.workout_detail(id).await? else {
            continue;
        };
        row.revision = snapshot(id, &detail);
        if !matches_remote(&detail, &row)
            || verified.is_some_and(|saved| *saved != row.revision)
            || matches!(&action, Action::Remove(selected) if !selected.contains(&row))
        {
            continue;
        }
        if !matches!(action, Action::Review) {
            ctx.igp.delete_custom_workout(id).await?;
            let live = ctx.igp.custom_workout_ids().await?;
            ensure!(
                !live.contains(&id),
                "Removal could not be verified. Refresh the list."
            );
            ctx.live_ids = live;
            ctx.settings.uploaded.remove(&row.event);
            ctx.settings.sent.remove(&row.event);
            ctx.settings.verified.remove(&row.event);
            store::save(&app, &ctx.settings)?;
            crate::log(&app, format!("Removed {} from iGPSPORT", row.title));
        }
        result.push(row);
    }
    result.sort_by(|a, b| b.date.cmp(&a.date));
    Ok(result)
}

#[tauri::command]
pub async fn review_cleanup(app: AppHandle) -> Result<Vec<Candidate>, String> {
    run(app, Action::Review).await.map_err(err)
}

#[tauri::command]
pub async fn remove_workouts(app: AppHandle, selected: Vec<Candidate>) -> Result<usize, String> {
    run(app, Action::Remove(selected))
        .await
        .map(|v| v.len())
        .map_err(err)
}

#[tauri::command]
pub async fn startup_cleanup(app: AppHandle) -> Result<usize, String> {
    run(app, Action::Startup)
        .await
        .map(|v| v.len())
        .map_err(err)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filters_by_age_and_status() {
        let now = parse_date("2026-12-20").unwrap();
        let mut p = Preferences::default();
        assert!(!p.automatic);
        assert!(!eligible(p, now - Duration::days(6), now, true));
        assert!(eligible(p, now - Duration::days(7), now, false));
        p.days = 0;
        assert!(!eligible(p, now + Duration::DAY, now, true));
        assert!(!eligible(p, now, now, false));
        assert!(eligible(p, now, now, true));
        p.completed = false;
        assert!(!eligible(p, now - Duration::DAY, now, true));
        p.missed = false;
        assert!(!eligible(p, now - Duration::DAY, now, false));
        p.automatic = true;
        assert!(p.validate().is_err());
    }

    #[test]
    fn only_unedited_uploads_of_ours_are_candidates() {
        let today = parse_date("2026-12-20").unwrap();
        let w = CalendarWorkout {
            event_id: 12,
            name: "Tempo".into(),
            description: String::new(),
            activity_type: "Ride".into(),
            workout_doc: serde_json::json!({ "steps": [{ "duration": 600 }] }),
            start_date: "2026-12-01".into(),
            load: None,
        };
        let ctx = || {
            let mut settings = store::Settings::default();
            settings.uploaded.insert("12".into(), 34);
            settings.sent.insert("12".into(), named_fingerprint(&w, Naming::Date));
            Ctx {
                settings,
                igp: crate::igpsport::Igp::at(String::new()),
                live_ids: [34].into(),
                calendar: vec![],
                completed: Default::default(),
                today: today.to_string(),
            }
        };
        let find = |c: &Ctx| candidate(c, &w, today, Preferences::default());

        // The title is the one it was sent with, whatever the naming setting is now.
        let row = find(&ctx()).unwrap();
        assert_eq!((row.id.as_str(), row.title.as_str(), row.completed), ("34", "1 Dec · Tempo", false));

        let mut gone = ctx();
        gone.live_ids.clear();
        assert!(find(&gone).is_none());
        let mut edited = ctx();
        edited.settings.sent.insert("12".into(), "other".into());
        assert!(find(&edited).is_none());
        let mut shared = ctx();
        shared.settings.uploaded.insert("13".into(), 34);
        assert!(find(&shared).is_none());
    }

    #[test]
    fn remote_revision_tracks_identity_and_edits() {
        let mut data = serde_json::json!({"title":"Ride","structure":[{"time":60}]});
        let first = snapshot(1, &data);
        assert_ne!(first, snapshot(2, &data));
        assert_eq!(first, snapshot(1, &serde_json::json!({"data":data})));
        data["structure"][0]["time"] = 120.into();
        assert_ne!(first, snapshot(1, &data));
    }

    #[test]
    fn rejects_unrelated_or_protected_workouts() {
        let row = Candidate {
            revision: String::new(),
            event: "12".into(),
            id: "34".into(),
            title: "Ride".into(),
            date: "2026-01-01".into(),
            completed: false,
        };
        let mut data = serde_json::json!({"id":34,"title":"Ride","structure":[{}]});
        assert!(matches_remote(&data, &row));
        data["id"] = 33.into();
        assert!(!matches_remote(&data, &row));
        data["id"] = "34".into();
        data["allowDeletion"] = false.into();
        assert!(!matches_remote(&data, &row));
        data["allowDeletion"] = true.into();
        data["title"] = "Renamed".into();
        assert!(!matches_remote(&data, &row));
    }
}
