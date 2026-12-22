//! Creating a workout on iGPSPORT without risking a duplicate, and checking what it stored.

use std::collections::{BTreeSet, HashSet};

use anyhow::{Context, Result};
use serde_json::Value;

use crate::{convert, igpsport::Igp};

/// The workout inside a detail response, which may or may not be wrapped in `data`.
pub fn payload(detail: &Value) -> &Value {
    detail.get("data").filter(|v| v.is_object()).unwrap_or(detail)
}

fn is_same(body: &Value, detail: &Value) -> bool {
    let (sent, stored) = (&body["data"], payload(detail));
    let title = |v: &Value| v["title"].as_str().map(|t| t.trim().to_owned());
    title(sent).is_some()
        && title(sent) == title(stored)
        && convert::difference(&sent["structure"], &stored["structure"]).is_none()
}

async fn find(igp: &Igp, ids: impl Iterator<Item = i64>, body: &Value) -> Result<Option<i64>> {
    for id in ids {
        if igp.workout_detail(id).await?.is_some_and(|d| is_same(body, &d)) {
            return Ok(Some(id));
        }
    }
    Ok(None)
}

/// Create a workout and return its id, or None if iGPSPORT rejected it.
///
/// iGPSPORT can save a workout even when its answer never arrives. So after a failure, and
/// before retrying an earlier one, look for a matching workout that appeared since the first
/// attempt. `known` holds the ids from before that attempt, `mapped` the ids that belong to
/// other plans, and `retry` the current ids when an earlier attempt is unconfirmed.
pub async fn create(
    igp: &Igp,
    body: &Value,
    known: &BTreeSet<i64>,
    mapped: &HashSet<i64>,
    retry: Option<&HashSet<i64>>,
) -> Result<Option<i64>> {
    let is_new = |id: &i64| !known.contains(id) && !mapped.contains(id);
    if let Some(live) = retry {
        let earlier = find(igp, live.iter().copied().filter(is_new), body)
            .await
            .context("couldn't check whether the last attempt was saved")?;
        if earlier.is_some() {
            return Ok(earlier);
        }
    }
    let answer = igp.upload_workout(body).await;
    if matches!(answer, Ok(Some(_))) {
        return answer;
    }
    let saved = async {
        let live = igp.custom_workout_ids().await?;
        find(igp, live.into_iter().filter(is_new), body).await
    };
    match saved.await {
        Ok(Some(id)) => Ok(Some(id)),
        _ => answer,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock_server::serve;
    use serde_json::json;
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };
    use tauri::async_runtime::block_on;

    fn body(title: &str) -> Value {
        let doc = json!({ "steps": [{ "duration": 600, "_power": { "value": 200 } }] });
        convert::icu_workout_to_igps(title, "", &doc, None).unwrap()
    }

    /// iGPSPORT with workouts 1 and 2 in it. `saved` is added as id 3 by the first create
    /// request, whose answer is lost. Counts create requests.
    fn flaky(saved: Option<Value>, already: bool) -> (Igp, Arc<AtomicUsize>) {
        let creates = Arc::new(AtomicUsize::new(0));
        let seen = creates.clone();
        let base = serve(move |path, _| {
            if path.contains("EditCustomWorkOut") {
                seen.fetch_add(1, Ordering::SeqCst);
                return None;
            }
            let there = saved.is_some() && (already || seen.load(Ordering::SeqCst) > 0);
            if path.contains("GetWorkOutDetail") {
                let detail = if path.ends_with("id=3") { saved.clone().unwrap()["data"].clone() } else { body("Tempo")["data"].clone() };
                return Some(json!({ "code": 0, "data": detail }));
            }
            let mut items = vec![json!({ "id": 1 }), json!({ "id": 2 })];
            if there {
                items.push(json!({ "id": 3 }));
            }
            Some(json!({ "code": 0, "data": { "items": items } }))
        });
        (Igp::at(base), creates)
    }

    #[test]
    fn lost_answer_finds_the_saved_workout() {
        let (igp, _) = flaky(Some(body("Tempo")), false);
        let id = block_on(create(&igp, &body("Tempo"), &[1, 2].into(), &HashSet::new(), None));
        assert_eq!(id.unwrap(), Some(3));
    }

    #[test]
    fn only_a_new_matching_workout_is_adopted() {
        // Nothing saved: ids 1 and 2 look the same but were there before.
        let (igp, _) = flaky(None, false);
        assert!(block_on(create(&igp, &body("Tempo"), &[1, 2].into(), &HashSet::new(), None)).is_err());
        // Something else appeared.
        let (igp, _) = flaky(Some(body("Other")), false);
        assert!(block_on(create(&igp, &body("Tempo"), &[1, 2].into(), &HashSet::new(), None)).is_err());
        // It belongs to another plan.
        let (igp, _) = flaky(Some(body("Tempo")), false);
        assert!(block_on(create(&igp, &body("Tempo"), &[1, 2].into(), &[3].into(), None)).is_err());
    }

    #[test]
    fn retry_does_not_create_again() {
        let (igp, creates) = flaky(Some(body("Tempo")), true);
        let live = HashSet::from([1, 2, 3]);
        let id = block_on(create(&igp, &body("Tempo"), &[1, 2].into(), &HashSet::new(), Some(&live)));
        assert_eq!(id.unwrap(), Some(3));
        assert_eq!(creates.load(Ordering::SeqCst), 0);
    }
}
