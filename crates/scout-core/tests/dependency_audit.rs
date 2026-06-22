//! Dependency audit test — ensures no forbidden crates in the dependency tree.
//!
//! Scout must not depend on:
//! - Vector/embedding crates (ndarray, linfa, smartcore, *-embed, *-vector, ann-*)
//! - Inference runtime crates (ort, candle, burn)

use std::process::Command;

const FORBIDDEN_PATTERNS: &[&str] = &[
    "ndarray",
    "linfa",
    "smartcore",
    "ort ",     // ONNX Runtime
    "candle-",  // Hugging Face Candle
    "burn ",    // Burn ML framework
    "faiss",
    "ann-",
    "-embed",
    "-vector",
];

#[test]
fn test_no_forbidden_dependencies() {
    let output = Command::new("cargo")
        .args(["tree", "--prefix", "none"])
        .output()
        .expect("Failed to run cargo tree");

    let tree = String::from_utf8_lossy(&output.stdout);
    let tree_lower = tree.to_lowercase();

    let mut violations = Vec::new();
    for pattern in FORBIDDEN_PATTERNS {
        if tree_lower.contains(&pattern.to_lowercase()) {
            // Check it's actually a crate name (not a substring of something else)
            for line in tree.lines() {
                if line.to_lowercase().contains(&pattern.to_lowercase()) {
                    violations.push(line.trim().to_string());
                }
            }
        }
    }

    assert!(
        violations.is_empty(),
        "Forbidden dependencies found:\n{}\n\nScout must not depend on vector, embedding, \
         or inference runtime crates. Retrieval is by graph walk only.",
        violations.join("\n")
    );
}
