//! iGPSPORT: login and custom-workout list/create via the mobile JSON API.

use std::collections::HashSet;

use anyhow::{bail, Context, Result};
use reqwest::Client;
use serde_json::{json, Value};

const BASE: &str = "https://prod.en.igpsport.com/service";

/// Integer from a JSON number or numeric string.
fn as_i64(v: &Value) -> Option<i64> {
    v.as_i64()
        .or_else(|| v.as_f64().map(|f| f as i64))
        .or_else(|| v.as_str()?.trim().parse().ok())
}

pub struct Igp {
    client: Client,
    token: String,
    base: String,
}

impl Igp {
    /// Continue an earlier login.
    pub fn resume(client: Client, token: String) -> Self {
        Self { client, token, base: BASE.into() }
    }

    #[cfg(test)]
    pub fn at(base: String) -> Self {
        let client = Client::builder().no_proxy().build().unwrap();
        Self { client, token: "test".into(), base }
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    fn api(&self, path: &str) -> String {
        format!("{}/mobile/api/WorkOut/{path}", self.base)
    }

    pub async fn login(client: Client, user: &str, password: &str) -> Result<Self> {
        let resp = client
            .post(format!("{BASE}/auth/account/login"))
            .json(&json!({ "appId": "igpsport-web", "username": user, "password": password }))
            .send()
            .await
            .context("could not reach iGPSPORT")?;
        let status = resp.status();
        if !status.is_success() { bail!("iGPSPORT login failed (HTTP {status})"); }
        let body: Value = resp
            .json()
            .await
            .with_context(|| format!("iGPSPORT login failed: HTTP {status}, non-JSON body"))?;

        let token = body
            .get("data")
            .and_then(|d| d.get("access_token"))
            .and_then(Value::as_str)
            .filter(|t| !t.is_empty());
        let Some(token) = token else {
            bail!("iGPSPORT login failed - check your email and password");
        };

        Ok(Self::resume(client, token.to_string()))
    }

    /// Every custom-workout id currently in the iGPSPORT account.
    pub async fn custom_workout_ids(&self) -> Result<HashSet<i64>> {
        const PAGE_SIZE: usize = 50;
        let url = self.api("CustomWorkout");
        let mut ids = HashSet::new();
        let mut page = 1;
        loop {
            let body: Value = self
                .client
                .get(&url)
                .query(&[("PageIndex", page.to_string()), ("PageSize", PAGE_SIZE.to_string())])
                .bearer_auth(&self.token)
                .send()
                .await
                .context("could not list iGPSPORT workouts")?
                .error_for_status()
                .context("iGPSPORT workout list failed")?
                .json()
                .await?;
            if body.get("code").and_then(Value::as_i64) != Some(0) {
                bail!("iGPSPORT rejected the workout list request");
            }
            let items = body
                .get("data")
                .and_then(|d| d.get("items"))
                .and_then(Value::as_array)
                .context("Missing iGPSPORT workout list")?;
            if items.is_empty() {
                break;
            }
            let before = ids.len();
            for item in items {
                let id = ["workoutId", "id", "workout_id"]
                    .iter()
                    .find_map(|k| item.get(*k).and_then(as_i64));
                ids.insert(id.context("Missing iGPSPORT workout ID")?);
            }
            if items.len() < PAGE_SIZE {
                break;
            }
            anyhow::ensure!(ids.len() > before, "Repeated workout list page");
            page += 1;
        }
        Ok(ids)
    }

    /// The workout as iGPSPORT stored it (its `structure` of steps), for read-back checks.
    pub async fn workout_detail(&self, id: i64) -> Result<Option<Value>> {
        let url = self.api("GetWorkOutDetail");
        let body: Value = self
            .client
            .get(url)
            .query(&[("id", id.to_string())])
            .bearer_auth(&self.token)
            .send()
            .await
            .context("could not reach iGPSPORT")?
            .json()
            .await?;
        if body.get("code").and_then(Value::as_i64) != Some(0) {
            return Ok(None);
        }
        Ok(body.get("data").cloned())
    }

    pub async fn delete_custom_workout(&self, id: i64) -> Result<()> {
        anyhow::ensure!(id > 0, "Invalid workout ID");
        let response = self.client.post(self.api("CustomWorkoutDel"))
            .bearer_auth(&self.token)
            .json(&json!({ "id": id }))
            .send().await?;
        anyhow::ensure!(response.status().is_success(), "Workout removal failed");
        let result: Value = response.json().await?;
        anyhow::ensure!(result["code"] == 0 && result["data"] == true,
            "iGPSPORT did not confirm removal");
        Ok(())
    }

    /// Create (or update, when body.data.id is set) a custom workout. Returns its id.
    pub async fn upload_workout(&self, body: &Value) -> Result<Option<i64>> {
        let url = self.api("EditCustomWorkOut");
        let resp = self
            .client
            .post(url)
            .bearer_auth(&self.token)
            .json(body)
            .send()
            .await
            .context("could not reach iGPSPORT")?;
        if !resp.status().is_success() {
            return Ok(None);
        }
        let data: Value = resp.json().await?;
        if data.get("code").and_then(Value::as_i64) != Some(0) {
            return Ok(None);
        }
        Ok(data.get("data").and_then(|d| d.get("workoutId")).and_then(as_i64))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock_server::serve;
    use tauri::async_runtime::block_on;

    #[test]
    fn lists_every_page() {
        let igp = Igp::at(serve(|path, _| {
            let ids = if path.contains("PageIndex=1&") { 1..=50 } else { 51..=53 };
            let items: Vec<Value> = ids.map(|i| json!({ "workoutId": i.to_string() })).collect();
            Some(json!({ "code": 0, "data": { "items": items } }))
        }));
        assert_eq!(block_on(igp.custom_workout_ids()).unwrap(), (1..=53).collect());
    }

    #[test]
    fn a_failed_list_is_never_an_empty_one() {
        for answer in [json!({ "code": 401 }), json!({ "code": 0 }), json!({ "code": 0, "data": { "items": [{}] } })] {
            let igp = Igp::at(serve(move |_, _| Some(answer.clone())));
            assert!(block_on(igp.custom_workout_ids()).is_err());
        }
    }

    #[test]
    fn removal_must_be_confirmed() {
        for (answer, ok) in [(json!({ "code": 0, "data": true }), true), (json!({ "code": 0, "data": false }), false)] {
            let igp = Igp::at(serve(move |_, body| {
                assert_eq!(body, json!({ "id": 7 }));
                Some(answer.clone())
            }));
            assert_eq!(block_on(igp.delete_custom_workout(7)).is_ok(), ok);
        }
    }
}
