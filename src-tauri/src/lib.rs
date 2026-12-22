mod cleanup;
mod preferences;
use preferences::{Naming, Preferences};
mod convert;
mod igpsport;
mod intervals;
#[cfg(test)]
mod mock_server;
mod profile;
mod send;
mod store;
mod updates;

// Account writes, uploads and installer launches must not overlap.
static EXCLUSIVE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
// Keep the settings file and vault reads consistent during background prefetch.
static ACCOUNT: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn account_guard() -> Result<std::sync::MutexGuard<'static, ()>> {
    ACCOUNT.lock().map_err(|_| anyhow!("Please restart igsync"))
}

use std::collections::HashSet;
use std::time::{Duration, Instant};

use anyhow::{anyhow, Context, Result};
use time::Date;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use convert::Unsendable;
use igpsport::Igp;
use intervals::CalendarWorkout;
use store::{Settings, ICU_API_KEY, IGP_PASSWORD};

/// intervals.icu sport types iGPSPORT custom workouts can represent (bike only).
const CYCLING_TYPES: &[&str] = &[
    "Ride",
    "MountainBikeRide",
    "GravelRide",
    "VirtualRide",
    "EBikeRide",
    "EMountainBikeRide",
    "TrackRide",
    "Cyclocross",
    "Handcycle",
    "Velomobile",
];

fn err(e: anyhow::Error) -> String {
    format!("{e:#}")
}

fn log(app: &AppHandle, msg: impl Into<String>) {
    let _ = app.emit("log", msg.into());
}

// ---------------------------------------------------------------- settings

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SettingsView {
    igp_user: String,
    has_password: bool,
    has_api_key: bool,
    preferences: Preferences,
}

#[tauri::command]
fn get_settings(app: AppHandle) -> Result<SettingsView, String> {
    (|| -> Result<SettingsView> {
        let _account = account_guard()?;
        let s = store::load(&app)?;
        Ok(SettingsView {
            igp_user: s.igp_user,
            preferences: s.preferences,
            has_password: store::get_secret(IGP_PASSWORD)?.is_some(),
            has_api_key: store::get_secret(ICU_API_KEY)?.is_some(),
        })
    })()
    .map_err(err)
}

fn validate_account(old: &str, user: &str, password: Option<&str>, key: Option<&str>) -> Result<()> {
    if user.is_empty() {
        anyhow::bail!("Enter your iGPSPORT email");
    }
    if old != user && (password.is_none() || key.is_none()) {
        anyhow::bail!("Enter both the password and API key for a new account");
    }
    Ok(())
}

/// Only an unchanged login may keep saved secrets.
#[tauri::command]
fn save_settings(
    app: AppHandle,
    igp_user: String,
    igp_password: Option<String>,
    api_key: Option<String>,
) -> Result<(), String> {
    (|| -> Result<()> {
        let _guard = EXCLUSIVE.try_lock().map_err(|_| anyhow!("Another operation is in progress"))?;
        let _account = account_guard()?;
        let mut s = store::load(&app)?;
        let user = igp_user.trim();
        let password = igp_password.filter(|p| !p.is_empty());
        let key = api_key.as_deref().map(str::trim).filter(|k| !k.is_empty());
        let changed = user != s.igp_user;
        validate_account(&s.igp_user, user, password.as_deref(), key)?;
        if changed {
            // A partial write must never pair a new login with old secrets.
            clear_secrets()?;
            s.igp_user = user.to_owned();
        }
        if changed || (key.is_some() && store::get_secret(ICU_API_KEY)?.as_deref() != key) {
            s.uploaded.clear();
            s.sent.clear();
            s.verified.clear();
            s.unconfirmed.clear();
            s.preferences.automatic = false;
        }
        store::save(&app, &s)?;
        forget_session();
        if let Some(p) = password {
            store::set_secret(IGP_PASSWORD, &p)?;
        }
        if let Some(k) = key {
            store::set_secret(ICU_API_KEY, k)?;
        }
        Ok(())
    })()
    .map_err(err)
}

#[tauri::command]
fn save_preferences(app: AppHandle, preferences: Preferences) -> Result<(), String> {
    let _guard = EXCLUSIVE.try_lock().map_err(|_| "Another operation is in progress")?;
    let _account = account_guard().map_err(err)?;
    preferences.validate().map_err(err)?;
    let mut settings = store::load(&app).map_err(err)?;
    settings.preferences = preferences;
    store::save(&app, &settings).map_err(err)
}

fn clear_secrets() -> Result<()> {
    // Attempt both even if the first operation fails.
    store::delete_secret(IGP_PASSWORD).and(store::delete_secret(ICU_API_KEY))
}

#[tauri::command]
fn forget_credentials(app: AppHandle) -> Result<(), String> {
    let _guard = EXCLUSIVE.try_lock().map_err(|_| "Another operation is in progress")?;
    let _account = account_guard().map_err(err)?;
    forget_session();
    clear_secrets().map_err(err)?;
    store::save(&app, &Settings::default()).map_err(err)
}

// ---------------------------------------------------------------- workouts

struct Ctx {
    settings: Settings,
    igp: Igp,
    live_ids: HashSet<i64>,
    calendar: Vec<CalendarWorkout>,
    /// Planned events intervals.icu has paired with a ride you did.
    completed: HashSet<i64>,
    /// Your local date: workouts before it are history and never sent.
    today: String,
}

fn parse_date(s: &str) -> Result<Date> {
    Date::parse(s, time::macros::format_description!("[year]-[month]-[day]")).with_context(|| format!("bad date {s:?}"))
}

fn read_account(app: &AppHandle) -> Result<(Settings, String, String)> {
    let _account = account_guard()?;
    let settings = store::load(app)?;
    if settings.igp_user.is_empty() {
        return Err(anyhow!("Set your iGPSPORT login in Settings first"));
    }
    let password = store::get_secret(IGP_PASSWORD)?
        .ok_or_else(|| anyhow!("Set your iGPSPORT password in Settings first"))?;
    let api_key = store::get_secret(ICU_API_KEY)?
        .ok_or_else(|| anyhow!("Set your intervals.icu API key in Settings first"))?;
    Ok((settings, password, api_key))
}

/// The last iGPSPORT login, kept in memory only so each week load or upload doesn't log in again.
struct Session {
    user: String,
    token: String,
    since: Instant,
}
static SESSION: std::sync::Mutex<Option<Session>> = std::sync::Mutex::new(None);
const SESSION_AGE: Duration = Duration::from_secs(30 * 60);

fn session() -> std::sync::MutexGuard<'static, Option<Session>> {
    SESSION.lock().unwrap_or_else(|e| e.into_inner())
}

fn forget_session() {
    *session() = None;
}

/// iGPSPORT and the ids of its custom workouts. Listing them doubles as the check that a
/// remembered login still works.
async fn open_igpsport(app: &AppHandle, client: &reqwest::Client, user: &str, password: &str) -> Result<(Igp, HashSet<i64>)> {
    let token = session()
        .as_ref()
        .filter(|s| s.user == user && s.since.elapsed() < SESSION_AGE)
        .map(|s| s.token.clone());
    if let Some(token) = token {
        let igp = Igp::resume(client.clone(), token);
        if let Ok(ids) = igp.custom_workout_ids().await {
            return Ok((igp, ids));
        }
        forget_session();
    }
    log(app, "Logging in to iGPSPORT…");
    let igp = Igp::login(client.clone(), user, password).await?;
    let ids = igp.custom_workout_ids().await?;
    *session() = Some(Session { user: user.into(), token: igp.token().into(), since: Instant::now() });
    Ok((igp, ids))
}

async fn prepare(app: &AppHandle, oldest: &str, newest: &str) -> Result<Ctx> {
    let (oldest, newest) = (parse_date(oldest)?, parse_date(newest)?);
    if newest < oldest {
        return Err(anyhow!("'To' date is before 'From' date"));
    }
    let (settings, password, api_key) = read_account(app)?;

    let client = reqwest::Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(format!("igsync/{}", app.package_info().version))
        .timeout(Duration::from_secs(30))
        .build()?;

    let (igp, live_ids) = open_igpsport(app, &client, &settings.igp_user, &password).await?;
    drop(password);
    log(app, format!("{} custom workouts on iGPSPORT.", live_ids.len()));

    log(app, format!("Fetching planned workouts {oldest} … {newest} from intervals.icu…"));
    let mut calendar = intervals::fetch_calendar_workouts(&client, &api_key, oldest, newest).await?;

    // Workouts you've already ridden: intervals.icu pairs the activity with the plan.
    let completed = intervals::fetch_completed_event_ids(&client, &api_key, oldest, newest).await?;
    calendar.sort_by(|a, b| a.start_date.cmp(&b.start_date));
    let done = calendar.iter().filter(|w| completed.contains(&w.event_id)).count();
    log(app, format!("{} planned workouts, {done} already done.", calendar.len()));

    let today = time::OffsetDateTime::now_local().context("Cannot determine local date")?.date().to_string();
    Ok(Ctx { settings, igp, live_ids, calendar, completed, today })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PlannedRow {
    event_id: i64,
    date: String,
    name: String,
    activity_type: String,
    /// "new" | "on_igpsport" | "changed" | "unsupported" | "no_steps" | "unconvertible" | "completed" | "missed"
    status: &'static str,
    /// Why an "unconvertible" workout can't be sent.
    problem: Option<String>,
    /// A "changed" workout that differs only by your naming setting, not by an edit.
    renamed: bool,
    duration_secs: f64,
    load: Option<f64>,
    profile: Vec<profile::Seg>,
    /// Full intervals.icu description: the step lines plus the coach's notes.
    description: String,
    /// intervals.icu `workout_doc.steps` as-is (with `_power` watts), for the detail view.
    steps: serde_json::Value,
    ftp: Option<f64>,
}

/// Per-workout upload state for the UI: "uploading" | "done" | "failed".
fn progress(app: &AppHandle, event_id: i64, state: &str) {
    let _ = app.emit("progress", serde_json::json!({ "eventId": event_id, "state": state }));
}

fn status_of(ctx: &Ctx, w: &CalendarWorkout) -> &'static str {
    if ctx.completed.contains(&w.event_id) {
        return "completed";
    }
    if w.start_date < ctx.today {
        return "missed";
    }
    if !CYCLING_TYPES.contains(&w.activity_type.as_str()) {
        return "unsupported";
    }
    match convert::icu_workout_to_igps(&w.name, &w.description, &w.workout_doc, None) {
        Ok(_) => {}
        Err(Unsendable::NoSteps) => return "no_steps",
        Err(Unsendable::Step(_)) => return "unconvertible",
    }
    let key = w.event_id.to_string();
    match ctx.settings.uploaded.get(&key) {
        Some(id) if ctx.live_ids.contains(id) => {
            // Sent before fingerprints existed: nothing to compare, assume it's current.
            match ctx.settings.sent.get(&key) {
                Some(h) if *h != named_fingerprint(w, ctx.settings.preferences.naming) => "changed",
                None if ctx.settings.preferences.naming != Naming::Original => "changed",
                _ => "on_igpsport",
            }
        }
        _ => "new",
    }
}

/// Whether a "changed" workout is the plan we sent, only under another name format.
fn is_renamed(ctx: &Ctx, w: &CalendarWorkout) -> bool {
    match ctx.settings.sent.get(&w.event_id.to_string()) {
        Some(sent) => cleanup::original_title(w, sent).is_some(),
        None => true,
    }
}

/// Stable fingerprint of what we send for a workout: name, description and the resolved
/// `workout_doc` (its `_power` watts follow FTP, so an FTP change counts as a change too).
/// FNV-1a over canonical JSON (serde_json sorts keys); std's hasher isn't stable across releases.
#[cfg(test)]
fn fingerprint(w: &CalendarWorkout) -> String {
    named_fingerprint(w, Naming::Original)
}

fn named_fingerprint(w: &CalendarWorkout, naming: Naming) -> String {
    let title = if naming == Naming::Original { w.name.clone() } else { naming.title(w) };
    let text = serde_json::json!([title, w.description, w.workout_doc]).to_string();
    fingerprint_text(&text)
}

fn fingerprint_text(text: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

#[tauri::command]
async fn preview(app: AppHandle, oldest: String, newest: String) -> Result<Vec<PlannedRow>, String> {
    let ctx = prepare(&app, &oldest, &newest).await.map_err(err)?;
    Ok(ctx
        .calendar
        .iter()
        .map(|w| {
            let segs = profile::profile(&w.workout_doc);
            let status = status_of(&ctx, w);
            PlannedRow {
                event_id: w.event_id,
                date: w.start_date.clone(),
                name: w.name.clone(),
                activity_type: w.activity_type.clone(),
                status,
                problem: (status == "unconvertible")
                    .then(|| convert::icu_workout_to_igps(&w.name, &w.description, &w.workout_doc, None).err())
                    .flatten()
                    .map(|e| e.to_string()),
                renamed: status == "changed" && is_renamed(&ctx, w),
                duration_secs: profile::duration(&w.workout_doc, &segs),
                load: w.load,
                profile: segs,
                description: w.description.clone(),
                steps: w.workout_doc.get("steps").cloned().unwrap_or_default(),
                ftp: w.workout_doc.get("ftp").and_then(serde_json::Value::as_f64),
            }
        })
        .collect())
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct UploadSummary {
    uploaded: u32,
    updated: u32,
    skipped: u32,
    failed: u32,
}

/// Upload planned workouts in the range. `event_ids` limits it to a selection. Workouts
/// edited since they were sent are updated in place; `force` re-sends unchanged ones too.
#[tauri::command]
async fn upload(
    app: AppHandle,
    oldest: String,
    newest: String,
    event_ids: Option<Vec<i64>>,
    force: bool,
) -> Result<UploadSummary, String> {
    let _guard = EXCLUSIVE.try_lock().map_err(|_| "Another operation is in progress")?;
    run_upload(&app, &oldest, &newest, event_ids, force).await.map_err(err)
}

async fn run_upload(
    app: &AppHandle,
    oldest: &str,
    newest: &str,
    event_ids: Option<Vec<i64>>,
    force: bool,
) -> Result<UploadSummary> {
    let mut ctx = prepare(app, oldest, newest).await?;
    let mut sum = UploadSummary::default();
    let selected: Option<HashSet<i64>> = event_ids.map(|v| v.into_iter().collect());

    let calendar = std::mem::take(&mut ctx.calendar);
    for w in &calendar {
        if selected.as_ref().is_some_and(|sel| !sel.contains(&w.event_id)) {
            continue;
        }
        let key = w.event_id.to_string();
        let label = format!("{} {}", w.start_date, w.name);

        // History stays off the bike: done, or a day that has passed.
        if ctx.completed.contains(&w.event_id) || w.start_date < ctx.today {
            if selected.is_some() {
                log(app, format!("↷ {label} — skipped, it's in the past"));
                sum.skipped += 1;
            }
            continue;
        }

        if !CYCLING_TYPES.contains(&w.activity_type.as_str()) {
            log(app, format!("↷ {label} — skipped, {} is not a bike workout", w.activity_type));
            sum.skipped += 1;
            continue;
        }

        let stored = ctx.settings.uploaded.get(&key).copied();
        let on_igp = stored.is_some_and(|id| ctx.live_ids.contains(&id));
        let naming = ctx.settings.preferences.naming;
        let print = named_fingerprint(w, naming);
        let changed = ctx.settings.sent.get(&key).map_or(naming != Naming::Original, |h| *h != print);
        if on_igp && !changed && !force {
            log(app, format!("↷ {label} — already on iGPSPORT"));
            sum.skipped += 1;
            continue;
        }

        let update_id = if on_igp { stored } else { None };
        let body = match convert::icu_workout_to_igps(&naming.title(w), &w.description, &w.workout_doc, update_id) {
            Ok(body) => body,
            Err(problem) => {
                log(app, format!("⚠ {label} — not sent: {problem}"));
                sum.skipped += 1;
                continue;
            }
        };
        let missing = convert::missing_targets(&w.workout_doc);
        if missing > 0 {
            log(app, format!("⚠ {label} — steps sent without a target: {missing}. Check your FTP and heart rate settings in intervals.icu"));
        }

        // Checkpoint before creating, so even a crash mid-request can't cause a duplicate.
        let retry = ctx.settings.unconfirmed.contains_key(&key);
        if update_id.is_none() && !retry {
            let known = ctx.live_ids.iter().copied().collect();
            ctx.settings.unconfirmed.insert(key.clone(), known);
            store::save(app, &ctx.settings)?;
        }

        log(app, format!("Uploading {label}…"));
        progress(app, w.event_id, "uploading");
        let res = if update_id.is_some() {
            ctx.igp.upload_workout(&body).await
        } else {
            let mapped = ctx.settings.uploaded.values().copied().collect();
            send::create(&ctx.igp, &body, &ctx.settings.unconfirmed[&key], &mapped, retry.then_some(&ctx.live_ids)).await
        };
        progress(app, w.event_id, if matches!(res, Ok(Some(_))) { "done" } else { "failed" });
        match res {
            Ok(Some(id)) => {
                if update_id.is_some() {
                    sum.updated += 1;
                    log(app, format!("✓ {label} — updated (workoutId {id})"));
                } else {
                    sum.uploaded += 1;
                    log(app, format!("✓ {label} — uploaded (workoutId {id})"));
                }
                ctx.live_ids.insert(id);
                ctx.settings.uploaded.insert(key.clone(), id);
                ctx.settings.sent.insert(key.clone(), print);
                ctx.settings.verified.remove(&key);
                ctx.settings.unconfirmed.remove(&key);
                // Checkpoint after each success so a later failure can't cause duplicates.
                store::save(app, &ctx.settings)?;
                if let Some(snapshot) = verify(app, &ctx.igp, id, &body, &label).await {
                    ctx.settings.verified.insert(key, snapshot);
                    store::save(app, &ctx.settings)?;
                }
            }
            Ok(None) => {
                sum.failed += 1;
                log(app, format!("✗ {label} — iGPSPORT rejected the workout"));
            }
            Err(e) => {
                sum.failed += 1;
                log(app, format!("✗ {label} — {e:#}"));
            }
        }
    }

    // Forget mappings for workouts you deleted on iGPSPORT, so they can be re-sent.
    let live = &ctx.live_ids;
    let before = ctx.settings.uploaded.len();
    ctx.settings.uploaded.retain(|_, id| live.contains(id));
    let uploaded = &ctx.settings.uploaded;
    ctx.settings.sent.retain(|k, _| uploaded.contains_key(k));
    ctx.settings.verified.retain(|k, _| uploaded.contains_key(k));
    if ctx.settings.uploaded.len() != before {
        store::save(app, &ctx.settings)?;
    }

    log(
        app,
        format!(
            "Done: {} uploaded, {} updated, {} skipped, {} failed.",
            sum.uploaded, sum.updated, sum.skipped, sum.failed
        ),
    );
    Ok(sum)
}

/// Read the workout back and check iGPSPORT kept every step, its length and its targets.
async fn verify(app: &AppHandle, igp: &Igp, id: i64, sent: &serde_json::Value, label: &str) -> Option<String> {
    let stored = match igp.workout_detail(id).await {
        Ok(Some(d)) => d,
        Ok(None) | Err(_) => {
            log(app, format!("  ? {label} — couldn't read it back to verify"));
            return None;
        }
    };
    let Some(structure) = send::payload(&stored).get("structure") else {
        log(app, format!("  ? {label} — read-back had no step list to compare"));
        return None;
    };
    if let Some(problem) = convert::difference(&sent["data"]["structure"], structure) {
        log(app, format!("  ⚠ {label} — iGPSPORT stored it differently: {problem}"));
        None
    } else {
        let got = convert::counts(structure);
        log(
            app,
            format!(
                "  ✓ verified on iGPSPORT: {} steps, {} with power/HR, {} with cadence",
                got.steps, got.main, got.second
            ),
        );
        Some(cleanup::snapshot(id, &stored))
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Must stay the first plugin. Two copies would overwrite each other's settings and
        // could send a workout twice, so a second launch just brings up the first window.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            updates::check_update,
            updates::install_update,
            get_settings,
            save_settings,
            save_preferences,
            cleanup::review_cleanup,
            cleanup::remove_workouts,
            cleanup::startup_cleanup,
            forget_credentials,
            preview,
            upload
        ])
        .run(tauri::generate_context!())
        .expect("error while running igsync");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_switch_requires_both_secrets() {
        assert!(validate_account("a", "a", None, None).is_ok());
        assert!(validate_account("a", "", Some("p"), Some("k")).is_err());
        assert!(validate_account("a", "b", None, Some("k")).is_err());
        assert!(validate_account("a", "b", Some("p"), None).is_err());
        assert!(validate_account("a", "b", Some("p"), Some("k")).is_ok());
    }

    #[test]
    fn calendar_dates_round_trip() {
        assert_eq!(parse_date("2028-02-29").unwrap().to_string(), "2028-02-29");
        assert!(parse_date("2027-02-29").is_err());
    }

    fn workout(name: &str, watts: i64) -> CalendarWorkout {
        CalendarWorkout {
            event_id: 1,
            name: name.into(),
            description: "notes".into(),
            activity_type: "Ride".into(),
            workout_doc: serde_json::json!({ "steps": [{ "duration": 600, "_power": { "value": watts } }] }),
            start_date: "2026-12-06".into(),
            load: None,
        }
    }

    #[test]
    fn naming_formats_and_change_detection() {
        let mut w = workout("Tempo", 200);
        w.workout_doc["duration"] = 5400.into();
        for (style, expected) in [
            (Naming::Original, "Tempo"),
            (Naming::Date, "6 Dec · Tempo"),
            (Naming::Weekday, "Sun · Tempo"),
            (Naming::DateWeekday, "6 Dec Sun · Tempo"),
            (Naming::Duration, "Tempo · 1h 30m"),
            (Naming::DateDuration, "6 Dec · Tempo · 1h 30m"),
        ] {
            assert_eq!(style.title(&w), expected);
        }
        let previous = named_fingerprint(&w, Naming::Date);
        assert_ne!(fingerprint(&w), previous);
        w.start_date = "2026-12-07".into();
        assert_ne!(named_fingerprint(&w, Naming::Date), previous);
        w.name = "é".repeat(100);
        let title = Naming::DateDuration.title(&w);
        assert_eq!(title.chars().count(), 64);
        assert!(title.ends_with("1h 30m"));
    }

    #[test]
    fn fingerprint_is_stable_and_tracks_edits() {
        let a = workout("Tempo", 200);
        assert_eq!(fingerprint(&a), fingerprint(&workout("Tempo", 200)));
        assert_eq!(fingerprint(&a).len(), 16);
        assert_ne!(fingerprint(&a), fingerprint(&workout("Tempo 2", 200)), "renamed");
        assert_ne!(fingerprint(&a), fingerprint(&workout("Tempo", 210)), "FTP / watts changed");
        // Moving it to another day isn't a change: iGPSPORT workouts have no date.
        let mut moved = workout("Tempo", 200);
        moved.start_date = "2026-12-08".into();
        assert_eq!(fingerprint(&a), fingerprint(&moved));
    }
}
