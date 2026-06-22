use anyhow::Result;
use clap::Parser;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[derive(Parser)]
#[command(name = "scout-server")]
#[command(about = "Stateless reasoning service for Scout — calls Qwen Cloud")]
struct Args {
    /// Port to listen on
    #[arg(short, long, default_value_t = 8080)]
    port: u16,

    /// Bind address
    #[arg(long, default_value = "0.0.0.0")]
    bind: String,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive("scout_server=info".parse().unwrap()),
        )
        .init();

    let args = Args::parse();
    let addr = format!("{}:{}", args.bind, args.port);

    tracing::info!("Starting scout-server on {}", addr);
    tracing::info!(
        "Qwen endpoint: {}",
        std::env::var("QWEN_ENDPOINT").unwrap_or_else(|_| {
            "https://dashscope.aliyuncs.com/compatible-mode/v1/chat/completions".to_string()
        })
    );
    tracing::info!(
        "Qwen model: {}",
        std::env::var("QWEN_MODEL").unwrap_or_else(|_| "qwen-turbo".to_string())
    );
    if std::env::var("DASHSCOPE_API_KEY").is_err() {
        tracing::warn!("DASHSCOPE_API_KEY not set — API calls will fail");
    }

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    tracing::info!("Listening on {}", addr);

    loop {
        let (stream, addr) = listener.accept().await?;
        tokio::spawn(async move {
            if let Err(e) = handle_connection(stream).await {
                tracing::error!("Connection error from {}: {}", addr, e);
            }
        });
    }
}

async fn handle_connection(stream: tokio::net::TcpStream) -> Result<()> {

    let (mut reader, mut writer) = stream.into_split();

    // Read request
    let mut buffer = Vec::new();
    let mut temp = [0u8; 4096];
    loop {
        let n = reader.read(&mut temp).await?;
        if n == 0 {
            break;
        }
        buffer.extend_from_slice(&temp[..n]);
        // Check for end of HTTP headers (double CRLF)
        if buffer.windows(4).any(|w| w == b"\r\n\r\n") {
            break;
        }
    }

    let request = String::from_utf8_lossy(&buffer);

    // Parse method and path
    let first_line = request.lines().next().unwrap_or("");
    let parts: Vec<&str> = first_line.split_whitespace().collect();
    if parts.len() < 2 {
        send_response(&mut writer, 400, "Bad Request").await?;
        return Ok(());
    }

    let method = parts[0];
    let path = parts[1];

    match (method, path) {
        ("GET", "/health") => {
            send_json(&mut writer, 200, &serde_json::json!({"status": "ok"})).await?;
        }
        ("POST", "/complete") => {
            // Read body (Content-Length)
            let body_start = buffer
                .windows(4)
                .position(|w| w == b"\r\n\r\n")
                .map(|p| p + 4)
                .unwrap_or(buffer.len());

            // Check if we need to read more (for larger bodies)
            let mut body = buffer[body_start..].to_vec();
            if let Some(content_length) = request
                .lines()
                .find(|l| l.to_lowercase().starts_with("content-length:"))
                .and_then(|l| l.split(':').nth(1))
                .and_then(|v| v.trim().parse::<usize>().ok())
            {
                while body.len() < content_length {
                    let n = reader.read(&mut temp).await?;
                    if n == 0 {
                        break;
                    }
                    body.extend_from_slice(&temp[..n]);
                }
            }

            let body_str = String::from_utf8_lossy(&body);
            match handle_complete(&body_str).await {
                Ok(response) => {
                    send_json(&mut writer, 200, &response).await?;
                }
                Err(e) => {
                    send_json(
                        &mut writer,
                        500,
                        &serde_json::json!({"error": e.to_string()}),
                    )
                    .await?;
                }
            }
        }
        _ => {
            send_response(&mut writer, 404, "Not Found").await?;
        }
    }

    Ok(())
}

async fn handle_complete(body: &str) -> Result<serde_json::Value> {
    let request: CompleteRequest =
        serde_json::from_str(body).map_err(|e| anyhow::anyhow!("Invalid JSON: {}", e))?;

    let completion = call_qwen_cloud(&request).await?;

    Ok(serde_json::json!({ "completion": completion }))
}

#[derive(serde::Deserialize)]
struct CompleteRequest {
    context: String,
    query: String,
    #[serde(default = "default_max_tokens")]
    max_tokens: usize,
}

fn default_max_tokens() -> usize {
    1024
}

/// Call Qwen Cloud API.
///
/// This is the file containing the Qwen Cloud API call,
/// as required by the hackathon proof.
///
/// **File:** `crates/scout-server/src/main.rs`
/// **Function:** `call_qwen_cloud()`
async fn call_qwen_cloud(request: &CompleteRequest) -> Result<String> {
    let api_key = std::env::var("DASHSCOPE_API_KEY")
        .map_err(|_| anyhow::anyhow!("DASHSCOPE_API_KEY not set"))?;

    let endpoint = std::env::var("QWEN_ENDPOINT").unwrap_or_else(|_| {
        "https://dashscope.aliyuncs.com/compatible-mode/v1/chat/completions".to_string()
    });

    let model =
        std::env::var("QWEN_MODEL").unwrap_or_else(|_| "qwen-turbo".to_string());

    let system_prompt =
        "You are Scout, a local-first memory agent. Use the provided context to \
         answer the user's query. If the context doesn't contain relevant \
         information, say so clearly."
            .to_string();

    let user_message = if request.context.is_empty() {
        request.query.clone()
    } else {
        format!(
            "Context:\n{}\n\n---\n\nQuestion: {}",
            request.context, request.query
        )
    };

    let body = serde_json::json!({
        "model": model,
        "messages": [
            {"role": "system", "content": system_prompt},
            {"role": "user", "content": user_message}
        ],
        "max_tokens": request.max_tokens,
    });

    let client = reqwest::Client::new();
    let response = client
        .post(&endpoint)
        .header("Authorization", format!("Bearer {}", api_key))
        .header("Content-Type", "application/json")
        .json(&body)
        .send()
        .await?;

    if !response.status().is_success() {
        let status = response.status();
        let error_body = response.text().await.unwrap_or_default();
        anyhow::bail!("Qwen API error ({}): {}", status, error_body);
    }

    let json: serde_json::Value = response.json().await?;

    // Parse the completion from the response
    let completion = json
        .get("choices")
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(|c| c.as_str())
        .unwrap_or("")
        .to_string();

    if completion.is_empty() {
        anyhow::bail!("Empty completion from Qwen API");
    }

    Ok(completion)
}

async fn send_response(
    writer: &mut tokio::net::tcp::OwnedWriteHalf,
    status: u16,
    message: &str,
) -> Result<()> {
    let status_text = match status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        500 => "Internal Server Error",
        _ => "Unknown",
    };

    let response = format!(
        "HTTP/1.1 {} {}\r\nContent-Length: {}\r\nContent-Type: text/plain\r\n\r\n{}",
        status,
        status_text,
        message.len(),
        message
    );

    writer.write_all(response.as_bytes()).await?;
    writer.flush().await?;
    Ok(())
}

async fn send_json(
    writer: &mut tokio::net::tcp::OwnedWriteHalf,
    status: u16,
    json: &serde_json::Value,
) -> Result<()> {
    let body = serde_json::to_string(json)?;
    let status_text = match status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        500 => "Internal Server Error",
        _ => "Unknown",
    };

    let response = format!(
        "HTTP/1.1 {} {}\r\nContent-Length: {}\r\nContent-Type: application/json\r\n\r\n{}",
        status,
        status_text,
        body.len(),
        body
    );

    writer.write_all(response.as_bytes()).await?;
    writer.flush().await?;
    Ok(())
}
