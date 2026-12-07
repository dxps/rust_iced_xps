use serde_json::json;

use crate::app::{API_BASE, Message};

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .build()
        .expect("reqwest client")
}

pub async fn list() -> Result<Vec<Message>, String> {
    let res = client()
        .get(format!("{API_BASE}/messages"))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !res.status().is_success() {
        return Err(format!("GET /messages -> {}", res.status()));
    }
    res.json::<Vec<Message>>().await.map_err(|e| e.to_string())
}

pub async fn create(content: String) -> Result<Message, String> {
    let res = client()
        .post(format!("{API_BASE}/messages"))
        .json(&json!({ "content": content }))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !res.status().is_success() {
        return Err(format!("POST /messages -> {}", res.status()));
    }
    res.json::<Message>().await.map_err(|e| e.to_string())
}

pub async fn update(id: String, content: String) -> Result<Message, String> {
    let res = client()
        .patch(format!("{API_BASE}/messages/{id}"))
        .json(&json!({ "content": content }))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !res.status().is_success() {
        return Err(format!("PATCH /messages/{id} -> {}", res.status()));
    }
    res.json::<Message>().await.map_err(|e| e.to_string())
}

pub async fn delete(id: String) -> Result<String, String> {
    let res = client()
        .delete(format!("{API_BASE}/messages/{id}"))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !res.status().is_success() {
        return Err(format!("DELETE /messages/{id} -> {}", res.status()));
    }
    Ok(id)
}
