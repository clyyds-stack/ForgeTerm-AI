use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct ModelsResponse {
    data: Vec<ModelItem>,
}

#[derive(Debug, Deserialize)]
struct ModelItem {
    id: String,
}

pub async fn fetch_model_ids(
    base_url: &str,
    api_key: &str,
    timeout_seconds: u64,
) -> Result<Vec<String>, String> {
    if api_key.trim().is_empty() {
        return Err("API Key 不能为空".to_string());
    }
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(timeout_seconds.max(1)))
        .build()
        .map_err(|error| format!("HTTP 客户端创建失败: {error}"))?;
    let url = format!("{}/models", base_url.trim_end_matches('/'));
    let response = client
        .get(url)
        .bearer_auth(api_key.trim())
        .send()
        .await
        .map_err(|error| format!("模型列表请求失败: {error}"))?;
    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        return Err(if body.trim().is_empty() {
            format!("模型列表请求失败: HTTP {status}")
        } else {
            format!("模型列表请求失败: HTTP {status} {body}")
        });
    }
    let mut models = response
        .json::<ModelsResponse>()
        .await
        .map_err(|error| format!("模型列表解析失败: {error}"))?
        .data
        .into_iter()
        .map(|model| model.id)
        .filter(|id| !id.trim().is_empty())
        .collect::<Vec<_>>();
    models.sort();
    models.dedup();
    Ok(models)
}
