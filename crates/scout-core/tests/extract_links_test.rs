//! Unit tests for wikilink extraction.

use scout_core::crawl::extract_links;

#[test]
fn test_extract_simple_link() {
    let links = extract_links("See [[Architecture]] for details.");
    assert_eq!(links, vec!["Architecture"]);
}

#[test]
fn test_extract_pipe_link() {
    let links = extract_links("Check [[target|Display Text]] here.");
    assert_eq!(links, vec!["target"]);
}

#[test]
fn test_extract_multiple_links() {
    let links = extract_links("[[A]] and [[B]] and [[C]]");
    assert_eq!(links, vec!["A", "B", "C"]);
}

#[test]
fn test_extract_no_links() {
    let links = extract_links("Just plain text, no wikilinks.");
    assert!(links.is_empty());
}

#[test]
fn test_extract_empty_text() {
    let links = extract_links("");
    assert!(links.is_empty());
}

#[test]
fn test_extract_links_in_code_block_ignored() {
    let text = r#"Here is [[RealLink]].

```
[[FakeLink]]
[[AnotherFake]]
```

And [[RealLink2]] after the code block."#;

    let links = extract_links(text);
    assert_eq!(links, vec!["RealLink", "RealLink2"]);
}

#[test]
fn test_extract_links_across_lines() {
    let text = r#"Line 1: [[Link1]]
Line 2: [[Link2|Second]]
Line 3: no link
Line 4: [[Link3]]"#;

    let links = extract_links(text);
    assert_eq!(links, vec!["Link1", "Link2", "Link3"]);
}

#[test]
fn test_extract_empty_link_ignored() {
    let links = extract_links("Valid [[link]] and empty [[]].");
    assert_eq!(links, vec!["link"]);
}

#[test]
fn test_extract_mixed_code_blocks() {
    let text = r#"[[Before]]

```rust
let x = [[in_code]];
```

[[After]]

```
[[also_in_code]]
```

[[Final]]"#;

    let links = extract_links(text);
    assert_eq!(links, vec!["Before", "After", "Final"]);
}
