use serde_json::{json, Value};

pub fn adf_to_text(val: &Value) -> String {
    if let Some(s) = val.as_str() {
        return s.to_string();
    }
    if val.is_null() {
        return String::new();
    }
    let mut out = String::new();
    walk_node(val, 0, 0, false, &mut out);
    while out.contains("\n\n\n") {
        out = out.replace("\n\n\n", "\n\n");
    }
    out.trim().to_string()
}

fn walk_children(node: &Value, depth: usize, list_depth: usize, in_list: bool, out: &mut String) {
    if let Some(content) = node.get("content").and_then(|v| v.as_array()) {
        for child in content {
            walk_node(child, depth + 1, list_depth, in_list, out);
        }
    }
}

fn walk_node(node: &Value, depth: usize, list_depth: usize, in_list: bool, out: &mut String) {
    if depth > 50 {
        return;
    }
    let node_type = match node.get("type").and_then(|t| t.as_str()) {
        Some(t) => t,
        None => return,
    };
    match node_type {
        "text" => {
            if let Some(text) = node.get("text").and_then(|t| t.as_str()) {
                let mut formatted = text.to_string();
                if let Some(marks) = node.get("marks").and_then(|m| m.as_array()) {
                    let has_code = marks.iter().any(|m| m.get("type").and_then(|t| t.as_str()) == Some("code"));
                    if has_code {
                        formatted = format!("`{formatted}`");
                    }
                    for m in marks {
                        if m.get("type").and_then(|t| t.as_str()) == Some("link") {
                            if let Some(href) = m.get("attrs").and_then(|a| a.get("href")).and_then(|h| h.as_str()) {
                                formatted.push_str(&format!(" ({href})"));
                            }
                        }
                    }
                }
                out.push_str(&formatted);
            }
        }
        "paragraph" => {
            walk_children(node, depth, list_depth, in_list, out);
            if in_list {
                out.push('\n');
            } else {
                out.push_str("\n\n");
            }
        }
        "heading" => {
            let level = match node.get("attrs").and_then(|a| a.get("level")).and_then(|l| l.as_u64()) {
                Some(l) if l > 0 => l as usize,
                _ => 1,
            };
            out.push_str(&"#".repeat(level));
            out.push(' ');
            walk_children(node, depth, list_depth, false, out);
            out.push_str("\n\n");
        }
        "bulletList" | "orderedList" => {
            let is_ordered = node_type == "orderedList";
            if let Some(items) = node.get("content").and_then(|v| v.as_array()) {
                for (idx, item) in items.iter().enumerate() {
                    let indent = "  ".repeat(list_depth);
                    if is_ordered {
                        out.push_str(&format!("{}{}. ", indent, idx + 1));
                    } else {
                        out.push_str(&format!("{}- ", indent));
                    }
                    if let Some(sub_content) = item.get("content").and_then(|v| v.as_array()) {
                        for sub in sub_content {
                            let sub_type = sub.get("type").and_then(|t| t.as_str()).unwrap_or("");
                            if sub_type == "bulletList" || sub_type == "orderedList" {
                                walk_node(sub, depth + 1, list_depth + 1, false, out);
                            } else {
                                walk_node(sub, depth + 1, list_depth, true, out);
                            }
                        }
                    }
                }
            }
            if list_depth == 0 {
                out.push('\n');
            }
        }
        "codeBlock" => {
            let lang = node.get("attrs").and_then(|a| a.get("language")).and_then(|l| l.as_str()).unwrap_or("");
            let mut code = String::new();
            if let Some(content) = node.get("content").and_then(|v| v.as_array()) {
                for child in content {
                    if let Some(t) = child.get("text").and_then(|t| t.as_str()) {
                        code.push_str(t);
                    }
                }
            }
            out.push_str(&format!("```{lang}\n{code}\n```\n\n"));
        }
        "blockquote" => {
            let mut inner = String::new();
            walk_children(node, depth, list_depth, false, &mut inner);
            for line in inner.lines() {
                out.push_str("> ");
                out.push_str(line);
                out.push('\n');
            }
            out.push('\n');
        }
        "hardBreak" => {
            out.push('\n');
        }
        "rule" => {
            out.push_str("---\n\n");
        }
        "mention" => {
            if let Some(text) = node.get("attrs").and_then(|a| a.get("text")).and_then(|t| t.as_str()) {
                if text.starts_with('@') {
                    out.push_str(text);
                } else {
                    out.push('@');
                    out.push_str(text);
                }
            }
        }
        "emoji" => {
            if let Some(text) = node.get("attrs").and_then(|a| a.get("text")).and_then(|t| t.as_str()) {
                out.push_str(text);
            } else if let Some(short_name) = node.get("attrs").and_then(|a| a.get("shortName")).and_then(|s| s.as_str()) {
                out.push_str(short_name);
            }
        }
        "inlineCard" | "blockCard" | "embedCard" => {
            if let Some(url) = node.get("attrs").and_then(|a| a.get("url")).and_then(|u| u.as_str()) {
                out.push_str(url);
            }
        }
        "media" | "mediaInline" => {
            out.push_str("[image/attachment]");
        }
        "mediaSingle" | "mediaGroup" => {
            walk_children(node, depth, list_depth, in_list, out);
        }
        "table" => {
            if let Some(rows) = node.get("content").and_then(|v| v.as_array()) {
                for row in rows {
                    let mut cells_text = Vec::new();
                    if let Some(cells) = row.get("content").and_then(|v| v.as_array()) {
                        for cell in cells {
                            let mut cell_buf = String::new();
                            walk_children(cell, depth + 1, list_depth, false, &mut cell_buf);
                            cells_text.push(cell_buf.trim().to_string());
                        }
                    }
                    out.push_str(&cells_text.join(" | "));
                    out.push('\n');
                }
            }
            out.push('\n');
        }
        "status" => {
            if let Some(text) = node.get("attrs").and_then(|a| a.get("text")).and_then(|t| t.as_str()) {
                out.push_str(&format!("[{text}]"));
            }
        }
        "date" => {
            if let Some(ts) = node.get("attrs").and_then(|a| a.get("timestamp")).and_then(|t| t.as_str()) {
                out.push_str(ts);
            }
        }
        _ => {
            walk_children(node, depth, list_depth, in_list, out);
        }
    }
}

pub fn text_to_adf(input: &str) -> Value {
    let normalized = input.replace("\r\n", "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();
    let mut blocks = Vec::new();
    let mut current_para: Vec<Value> = Vec::new();
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();
        if let Some(stripped) = trimmed.strip_prefix("```") {
            if !current_para.is_empty() {
                blocks.push(json!({
                    "type": "paragraph",
                    "content": current_para
                }));
                current_para = Vec::new();
            }
            let lang = stripped.trim();
            let mut code_lines = Vec::new();
            i += 1;
            while i < lines.len() && lines[i].trim() != "```" {
                code_lines.push(lines[i]);
                i += 1;
            }
            if i < lines.len() && lines[i].trim() == "```" {
                i += 1;
            }
            let joined = code_lines.join("\n");
            let mut block = serde_json::Map::new();
            block.insert("type".to_string(), json!("codeBlock"));
            if !lang.is_empty() {
                block.insert("attrs".to_string(), json!({"language": lang}));
            }
            if joined.is_empty() {
                block.insert("content".to_string(), json!([]));
            } else {
                block.insert("content".to_string(), json!([{"type": "text", "text": joined}]));
            }
            blocks.push(Value::Object(block));
            continue;
        }

        if trimmed.is_empty() {
            if !current_para.is_empty() {
                blocks.push(json!({
                    "type": "paragraph",
                    "content": current_para
                }));
                current_para = Vec::new();
            }
            i += 1;
            continue;
        }

        if !current_para.is_empty() {
            current_para.push(json!({"type": "hardBreak"}));
        }
        current_para.push(json!({"type": "text", "text": line}));
        i += 1;
    }

    if !current_para.is_empty() {
        blocks.push(json!({
            "type": "paragraph",
            "content": current_para
        }));
    }

    json!({
        "type": "doc",
        "version": 1,
        "content": blocks
    })
}

fn contains_media(node: &Value) -> bool {
    if let Some(t) = node.get("type").and_then(|v| v.as_str()) {
        if t == "media" || t == "mediaSingle" || t == "mediaGroup" || t == "mediaInline" {
            return true;
        }
    }
    if let Some(content) = node.get("content").and_then(|v| v.as_array()) {
        for child in content {
            if contains_media(child) {
                return true;
            }
        }
    }
    false
}

pub fn keep_media(old: &Value, mut new: Value) -> Value {
    let old_content = match old.get("content").and_then(|v| v.as_array()) {
        Some(arr) => arr,
        None => return new,
    };
    let media_blocks: Vec<Value> = old_content
        .iter()
        .filter(|block| contains_media(block))
        .cloned()
        .collect();
    if media_blocks.is_empty() {
        return new;
    }
    let mut existing_sigs = std::collections::HashSet::new();
    if let Some(arr) = new.get("content").and_then(|v| v.as_array()) {
        for item in arr {
            existing_sigs.insert(item.to_string());
        }
    }
    let to_append: Vec<Value> = media_blocks
        .into_iter()
        .filter(|b| !existing_sigs.contains(&b.to_string()))
        .collect();

    if let Some(arr) = new.get_mut("content").and_then(|v| v.as_array_mut()) {
        arr.extend(to_append);
    } else if let Some(obj) = new.as_object_mut() {
        obj.insert("content".to_string(), Value::Array(to_append));
    }
    new
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_no_empty_text_nodes(val: &Value) {
        if let Some(obj) = val.as_object() {
            if obj.get("type").and_then(|t| t.as_str()) == Some("text") {
                let text = obj.get("text").and_then(|t| t.as_str()).unwrap();
                assert!(!text.is_empty());
            }
            for (_, v) in obj {
                assert_no_empty_text_nodes(v);
            }
        } else if let Some(arr) = val.as_array() {
            for item in arr {
                assert_no_empty_text_nodes(item);
            }
        }
    }

    #[test]
    fn test_text_to_adf_round_trip() {
        let adf = text_to_adf("a\nb\n\nc");
        let content = adf["content"].as_array().unwrap();
        assert_eq!(content.len(), 2);
        let p1_content = content[0]["content"].as_array().unwrap();
        assert_eq!(p1_content.len(), 3);
        assert_eq!(p1_content[0]["text"], "a");
        assert_eq!(p1_content[1]["type"], "hardBreak");
        assert_eq!(p1_content[2]["text"], "b");
        let p2_content = content[1]["content"].as_array().unwrap();
        assert_eq!(p2_content.len(), 1);
        assert_eq!(p2_content[0]["text"], "c");
    }

    #[test]
    fn test_code_fence_language() {
        let adf = text_to_adf("```rust\nfn main() {}\n```");
        let content = adf["content"].as_array().unwrap();
        assert_eq!(content.len(), 1);
        assert_eq!(content[0]["type"], "codeBlock");
        assert_eq!(content[0]["attrs"]["language"], "rust");
        assert_eq!(content[0]["content"][0]["text"], "fn main() {}");
    }

    #[test]
    fn test_blank_lines_empty_content_and_no_empty_text() {
        let adf = text_to_adf("   \n\n\n  \n");
        assert_eq!(adf["content"].as_array().unwrap().len(), 0);
        assert_no_empty_text_nodes(&adf);

        let adf2 = text_to_adf("hello world");
        assert_no_empty_text_nodes(&adf2);
    }

    #[test]
    fn test_adf_to_text_full_sample() {
        let sample = json!({
            "type": "doc",
            "version": 1,
            "content": [
                {
                    "type": "paragraph",
                    "content": [
                        {"type": "text", "text": "Hello "},
                        {"type": "mention", "attrs": {"text": "Lirik"}},
                        {"type": "text", "text": " and visit "},
                        {"type": "text", "text": "here", "marks": [{"type": "link", "attrs": {"href": "https://example.com"}}]}
                    ]
                },
                {
                    "type": "bulletList",
                    "content": [
                        {
                            "type": "listItem",
                            "content": [
                                {"type": "paragraph", "content": [{"type": "text", "text": "Item 1"}]},
                                {
                                    "type": "bulletList",
                                    "content": [
                                        {
                                            "type": "listItem",
                                            "content": [{"type": "paragraph", "content": [{"type": "text", "text": "Nested"}]}]
                                        }
                                    ]
                                }
                            ]
                        }
                    ]
                },
                {
                    "type": "codeBlock",
                    "attrs": {"language": "rust"},
                    "content": [
                        {"type": "text", "text": "let x = 1;"}
                    ]
                },
                {
                    "type": "mediaSingle",
                    "content": [
                        {"type": "media", "attrs": {"id": "123"}}
                    ]
                }
            ]
        });
        let text = adf_to_text(&sample);
        assert!(text.contains("Hello @Lirik and visit here (https://example.com)"));
        assert!(text.contains("- Item 1"));
        assert!(text.contains("  - Nested"));
        assert!(text.contains("```rust\nlet x = 1;\n```"));
        assert!(text.contains("[image/attachment]"));
    }

    #[test]
    fn test_keep_media_preserves_media_single() {
        let old = json!({
            "type": "doc",
            "version": 1,
            "content": [
                {
                    "type": "paragraph",
                    "content": [{"type": "text", "text": "old text"}]
                },
                {
                    "type": "mediaSingle",
                    "content": [{"type": "media", "attrs": {"id": "999"}}]
                }
            ]
        });
        let new = text_to_adf("new text");
        let merged = keep_media(&old, new);
        let content = merged["content"].as_array().unwrap();
        assert_eq!(content.len(), 2);
        assert_eq!(content[0]["type"], "paragraph");
        assert_eq!(content[1]["type"], "mediaSingle");
    }
}
