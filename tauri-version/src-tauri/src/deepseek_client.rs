use ai_operations_assistant::DeepSeekTerminalExplainRequest;
use std::time::Duration;

pub async fn send_deepseek_request(
    request: DeepSeekTerminalExplainRequest,
) -> Result<String, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|error| format!("DeepSeek client setup failed: {error}"))?;
    let response = client
        .post(&request.url)
        .header(reqwest::header::AUTHORIZATION, request.authorization)
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .json(&request.body)
        .send()
        .await
        .map_err(|error| format!("DeepSeek 请求失败: {error}"))?;
    let status = response.status();
    let text = response
        .text()
        .await
        .map_err(|error| format!("读取 DeepSeek 响应失败: {error}"))?;
    if !status.is_success() {
        return Err(format!("DeepSeek 返回错误 {status}: {text}"));
    }
    Ok(text)
}
