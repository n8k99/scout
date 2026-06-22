//! Dispatch implementations for reasoning.
//!
//! M01 provides a local/offline stub. M03 adds QwenDispatch.

use crate::types::Payload;

/// Trait for reasoning dispatch implementations.
pub trait Dispatch {
    /// Generate an answer given the recall payload and user query.
    fn answer(&self, payload: &Payload, query: &str) -> String;
}

/// Local/offline dispatch — produces a templated response from recall context.
/// This is the M01 implementation; it makes no external API calls.
pub struct LocalDispatch;

impl Dispatch for LocalDispatch {
    fn answer(&self, payload: &Payload, query: &str) -> String {
        if payload.ranked.is_empty() {
            return format!(
                "I don't have any relevant context for your query: \"{}\".\n\
                Try asking about a topic in your memory notes.",
                query
            );
        }

        let mut response = String::new();
        response.push_str(&format!("Based on {} relevant note(s):\n\n", payload.ranked.len()));

        for (i, node) in payload.ranked.iter().enumerate() {
            response.push_str(&format!(
                "**From {}** (relevance: {:.0}%):\n{}\n\n",
                node.title,
                node.score * 100.0,
                truncate_body(&node.body, 500),
            ));

            if i >= 4 {
                response.push_str(&format!(
                    "... and {} more note(s). See full recall for details.\n",
                    payload.ranked.len() - 5
                ));
                break;
            }
        }

        response
    }
}

/// Qwen Cloud dispatch — calls the reasoning service HTTP endpoint.
///
/// This is the M03 implementation that connects local memory to
/// remote reasoning via the single dispatch seam.
pub struct QwenDispatch {
    /// URL of the reasoning service (e.g. http://localhost:8080).
    pub service_url: String,
    /// Request timeout in seconds.
    pub timeout_secs: u64,
}

impl QwenDispatch {
    pub fn new(service_url: String) -> Self {
        Self {
            service_url,
            timeout_secs: 30,
        }
    }

    pub fn with_timeout(mut self, secs: u64) -> Self {
        self.timeout_secs = secs;
        self
    }
}

impl Dispatch for QwenDispatch {
    fn answer(&self, payload: &Payload, query: &str) -> String {
        let context = payload.context_text();
        let max_tokens = std::cmp::max(256, payload.total_text_len() / 4);

        let request_body = serde_json::json!({
            "context": context,
            "query": query,
            "max_tokens": max_tokens,
        });

        let client = reqwest::blocking::Client::builder()
            .timeout(std::time::Duration::from_secs(self.timeout_secs))
            .build();

        let client = match client {
            Ok(c) => c,
            Err(e) => return format!("Error creating HTTP client: {}", e),
        };

        let url = format!("{}/complete", self.service_url);
        let response = client
            .post(&url)
            .json(&request_body)
            .send();

        match response {
            Ok(resp) => {
                if resp.status().is_success() {
                    let json: serde_json::Value = match resp.json() {
                        Ok(j) => j,
                        Err(e) => return format!("Error parsing response: {}", e),
                    };
                    json.get("completion")
                        .and_then(|c| c.as_str())
                        .unwrap_or("No completion in response")
                        .to_string()
                } else {
                    let status = resp.status();
                    let error_text = resp.text().unwrap_or_default();
                    format!("Service error ({}): {}", status, error_text)
                }
            }
            Err(e) => {
                format!(
                    "Could not reach reasoning service at {}: {}",
                    self.service_url, e
                )
            }
        }
    }
}

fn truncate_body(body: &str, max_chars: usize) -> String {
    if body.len() <= max_chars {
        body.to_string()
    } else {
        format!("{}...", &body[..max_chars])
    }
}
