use talus_content::lore::lore_book;

#[test]
fn wraps_words_to_the_vanilla_page_width() {
    let book = lore_book("Lore", "Bram", "the old ferryman waits by the river").unwrap();
    assert_eq!(book.pages, vec!["the old ferryman\nwaits by the river"]);
}

#[test]
fn keeps_paragraph_breaks() {
    let book = lore_book("Lore", "Bram", "one\n\ntwo").unwrap();
    assert_eq!(book.pages, vec!["one\n\ntwo"]);
}

#[test]
fn splits_words_longer_than_a_line_by_characters() {
    let book = lore_book("Lore", "Bram", &"é".repeat(20)).unwrap();
    assert_eq!(book.pages, vec![format!("{}\né", "é".repeat(19))]);
}

#[test]
fn starts_a_new_page_after_fourteen_lines() {
    let book = lore_book("Lore", "Bram", &"line\n".repeat(15)).unwrap();
    assert_eq!(book.pages.len(), 2);
    assert_eq!(book.pages[0].lines().count(), 14);
    assert_eq!(book.pages[1], "line");
}

#[test]
fn allows_one_hundred_pages_and_rejects_more() {
    assert_eq!(
        lore_book("L", "B", &"x\n".repeat(1400))
            .unwrap()
            .pages
            .len(),
        100
    );
    assert!(lore_book("L", "B", &"x\n".repeat(1401)).is_err());
}

#[test]
fn rejects_invalid_title_author_and_text() {
    let long_title = "t".repeat(33);
    let long_author = "a".repeat(17);
    for (title, author, text) in [
        ("", "B", "x"),
        (long_title.as_str(), "B", "x"),
        ("L", "", "x"),
        ("L", long_author.as_str(), "x"),
        ("L\n", "B", "x"),
        ("L", "B", "  \n "),
        ("L", "B", "\u{a7}kx"),
        ("L", "B", "a\u{0}b"),
    ] {
        assert!(
            lore_book(title, author, text).is_err(),
            "{title:?} {author:?} {text:?}"
        );
    }
}
