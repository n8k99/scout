//! Write-back persistence — append dated, wikilinked exchange records.

use anyhow::Result;
use chrono::Local;
use sha2::{Digest, Sha256};
use slug::slugify;
use std::fs;
use std::path::{Path, PathBuf};

/// Write-back manager for the memory root.
pub struct WriteBack {
    root: PathBuf,
}

impl WriteBack {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    /// Write an exchange as a dated markdown record.
    /// Returns the path of the created file.
    pub fn write_exchange(
        &self,
        query: &str,
        response: &str,
        referenced_paths: &[PathBuf],
    ) -> Result<PathBuf> {
        let dir = self.root.join("Scout");
        fs::create_dir_all(&dir)?;

        // Check idempotency: same query within 1 hour
        if let Some(existing) = self.find_recent_duplicate(query)? {
            return Ok(existing);
        }

        let now = Local::now();
        let date_str = now.format("%Y-%m-%d");
        let slug = slugify(query);
        let slug = if slug.is_empty() {
            "recall".to_string()
        } else {
            slug
        };
        let filename = format!("{} - {}.md", date_str, slug);
        let filepath = dir.join(&filename);

        // Handle filename collisions by appending a counter
        let filepath = self.unique_path(&filepath)?;

        let query_hash = Self::hash_query(query);

        // Build wikilinks to referenced nodes
        let wikilinks: String = referenced_paths
            .iter()
            .filter_map(|p| p.file_stem())
            .map(|s| {
                let name = s.to_string_lossy();
                // Capitalize first letter for title-style wikilink
                let mut chars = name.chars();
                match chars.next() {
                    None => String::new(),
                    Some(c) => {
                        let capitalized = c.to_uppercase().to_string() + chars.as_str();
                        format!("[[{}]]", capitalized)
                    }
                }
            })
            .collect::<Vec<_>>()
            .join(" ");

        let content = format!(
            r#"---
date: {}
type: "[[Recall]]"
query: "{}"
query_hash: {}
---

# {}

Tags: {}

## Question

{}

## Answer

{}
"#,
            now.to_rfc3339(),
            query.replace('"', ""),
            query_hash,
            query,
            wikilinks,
            query,
            response,
        );

        fs::write(&filepath, content)?;
        Ok(filepath)
    }

    /// Find a recent duplicate of the same query (within 1 hour).
    fn find_recent_duplicate(&self, query: &str) -> Result<Option<PathBuf>> {
        let dir = self.root.join("Scout");
        if !dir.exists() {
            return Ok(None);
        }

        let query_hash = Self::hash_query(query);
        let one_hour_ago = chrono::Local::now() - chrono::Duration::hours(1);

        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            let path = entry.path();
            if !path.extension().map(|e| e == "md").unwrap_or(false) {
                continue;
            }

            let content = match fs::read_to_string(&path) {
                Ok(c) => c,
                Err(_) => continue,
            };

            // Check if file contains the query hash (stored in frontmatter)
            if content.contains(&format!("query_hash: {}", query_hash)) {
                // Check timestamp
                if let Some(date_line) = content.lines().find(|l| l.starts_with("date:")) {
                    if let Some(date_str) = date_line.strip_prefix("date:") {
                        if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(date_str.trim()) {
                            let local_dt = dt.with_timezone(&chrono::Local);
                            if local_dt >= one_hour_ago {
                                return Ok(Some(path));
                            }
                        }
                    }
                }
            }
        }

        Ok(None)
    }

    /// Create a unique path if the file already exists.
    fn unique_path(&self, base: &Path) -> Result<PathBuf> {
        if !base.exists() {
            return Ok(base.to_path_buf());
        }

        let stem = base.file_stem().unwrap().to_string_lossy();
        let ext = base.extension().unwrap().to_string_lossy();
        let parent = base.parent().unwrap();

        for i in 2..100 {
            let candidate = parent.join(format!("{} ({i}).{}", stem, ext));
            if !candidate.exists() {
                return Ok(candidate);
            }
        }

        anyhow::bail!("Too many duplicate files for {}", base.display());
    }

    fn hash_query(query: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(query.as_bytes());
        let result = hasher.finalize();
        format!("{:x}", result)
    }
}

/// Helper to write an exchange record and also update the frontmatter with hash.
pub fn write_exchange_with_hash(
    writer: &WriteBack,
    query: &str,
    response: &str,
    referenced_paths: &[PathBuf],
) -> Result<PathBuf> {
    let dir = writer.root.join("Scout");
    fs::create_dir_all(&dir)?;

    if let Some(existing) = writer.find_recent_duplicate(query)? {
        return Ok(existing);
    }

    let now = Local::now();
    let date_str = now.format("%Y-%m-%d");
    let slug = slugify(query);
    let slug = if slug.is_empty() { "recall".to_string() } else { slug };
    let filename = format!("{} - {}.md", date_str, slug);
    let filepath = writer.unique_path(&dir.join(&filename))?;

    let query_hash = WriteBack::hash_query(query);

    let wikilinks: String = referenced_paths
        .iter()
        .filter_map(|p| p.file_stem())
        .map(|s| format!("[[{}]]", s.to_string_lossy()))
        .collect::<Vec<_>>()
        .join(" ");

    let content = format!(
        r#"---
date: {}
type: "[[Recall]]"
query: "{}"
query_hash: {}
---

# {}

Tags: {}

## Question

{}

## Answer

{}
"#,
        now.to_rfc3339(),
        query.replace('"', ""),
        query_hash,
        query,
        wikilinks,
        query,
        response,
    );

    fs::write(&filepath, content)?;
    Ok(filepath)
}
