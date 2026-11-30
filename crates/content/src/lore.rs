use crate::quest::WrittenBook;

const LINE_CHARS: usize = 19;
const PAGE_LINES: usize = 14;
const MAX_PAGES: usize = 100;
const MAX_TITLE_CHARS: usize = 32;
const MAX_AUTHOR_CHARS: usize = 16;

/** Wraps by character count, which only approximates the client's pixel-width layout. */
pub fn lore_book(title: &str, author: &str, text: &str) -> Result<WrittenBook, String> {
    validate_heading("title", title, MAX_TITLE_CHARS)?;
    validate_heading("author", author, MAX_AUTHOR_CHARS)?;
    if text.trim().is_empty() {
        return Err("text must not be blank".to_string());
    }
    if text
        .chars()
        .any(|c| (c.is_control() && c != '\n') || c == '§')
    {
        return Err("text contains a forbidden character".to_string());
    }

    let lines: Vec<String> = text.trim_end().lines().flat_map(wrap_paragraph).collect();
    if lines.len() > PAGE_LINES * MAX_PAGES {
        return Err("text does not fit in 100 pages".to_string());
    }

    Ok(WrittenBook {
        title: title.to_string(),
        author: author.to_string(),
        pages: lines
            .chunks(PAGE_LINES)
            .map(|page| page.join("\n"))
            .collect(),
    })
}

fn validate_heading(field: &str, value: &str, max_chars: usize) -> Result<(), String> {
    let is_forbidden = value.chars().any(|c| c.is_control() || c == '§');
    if value.trim().is_empty() || value.chars().count() > max_chars || is_forbidden {
        return Err(format!("invalid book {field}"));
    }
    Ok(())
}

fn wrap_paragraph(paragraph: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in paragraph.split_whitespace() {
        let joined_chars = line.chars().count() + 1 + word.chars().count();
        if !line.is_empty() && joined_chars <= LINE_CHARS {
            line.push(' ');
            line.push_str(word);
            continue;
        }
        if !line.is_empty() {
            lines.push(std::mem::take(&mut line));
        }
        for character in word.chars() {
            if line.chars().count() == LINE_CHARS {
                lines.push(std::mem::take(&mut line));
            }
            line.push(character);
        }
    }
    lines.push(line);
    lines
}
