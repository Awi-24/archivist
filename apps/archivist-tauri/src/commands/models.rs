/// Lists available models from a running LLM provider (Ollama or OpenAI-compat).
#[tauri::command]
pub async fn list_models(provider: String, url: String) -> Result<Vec<String>, String> {
    let base = url.trim_end_matches('/');
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
        .map_err(|e| e.to_string())?;

    match provider.as_str() {
        "ollama" => {
            let resp = client
                .get(format!("{base}/api/tags"))
                .send()
                .await
                .map_err(|e| format!("Cannot reach Ollama at {base}: {e}"))?;
            let json: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
            let models = json["models"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|m| m["name"].as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();
            Ok(models)
        }
        _ => {
            // OpenAI-compatible (LM Studio, etc.)
            let resp = client
                .get(format!("{base}/v1/models"))
                .send()
                .await
                .map_err(|e| format!("Cannot reach LM Studio at {base}: {e}"))?;
            let json: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
            let models = json["data"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|m| m["id"].as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();
            Ok(models)
        }
    }
}
