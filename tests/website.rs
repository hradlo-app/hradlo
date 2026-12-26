//! The website in `docs`: the guide and the first page have to say the same in all languages.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

const OTHERS: [&str; 2] = ["cs", "de"];

fn docs() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("docs")
}

fn read(file: &Path) -> String {
    fs::read_to_string(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()))
}

/// Pages that are in every language, `development.md` is only for people who write the code
fn pages() -> BTreeSet<String> {
    let guide = |folder: PathBuf| -> BTreeSet<String> {
        fs::read_dir(folder)
            .unwrap()
            .map(|f| format!("guide/{}", f.unwrap().file_name().to_string_lossy()))
            .collect()
    };
    let mut pages = guide(docs().join("guide"));
    for language in OTHERS {
        assert_eq!(
            guide(docs().join(language).join("guide")),
            pages,
            "{language}"
        );
    }
    pages.insert("command-stations.md".into());
    pages
}

/// Where links of a page lead: `](…)` in Markdown, `href="…"` and `src="…"` in HTML
fn links(text: &str) -> Vec<String> {
    ["](", "href=\"", "src=\"", "poster=\""]
        .iter()
        .flat_map(|start| text.split(start).skip(1))
        .map(|rest| rest.split([')', '"']).next().unwrap().to_string())
        .collect()
}

/// The text of a numbered step, such as `2. Click "Go".`
fn step(line: &str) -> Option<&str> {
    let (number, text) = line.split_once(". ")?;
    (!number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())).then_some(text)
}

/// Paragraphs, items of lists and cells of tables without the marks of Markdown, and whether
/// they are numbered steps
fn blocks(text: &str) -> Vec<(bool, String)> {
    let mut blocks: Vec<(bool, String)> = Vec::new();
    let mut open = false;
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with(['#', '!', '<']) {
            open = false;
        } else if line.starts_with('|') {
            blocks.extend(line.split('|').map(|cell| (false, cell.to_string())));
            open = false;
        } else if let Some(rest) = step(line) {
            blocks.push((true, rest.to_string()));
            open = true;
        } else if let Some(rest) = line.strip_prefix("- ") {
            blocks.push((false, rest.to_string()));
            open = true;
        } else if open {
            let last = &mut blocks.last_mut().unwrap().1;
            last.push(' ');
            last.push_str(line);
        } else {
            blocks.push((false, line.to_string()));
            open = true;
        }
    }
    for (_, text) in &mut blocks {
        // the address of a link is not read
        while let Some(at) = text.find("](") {
            let end = at + text[at..].find(')').unwrap();
            text.replace_range(at..=end, "");
        }
        text.retain(|c| !matches!(c, '*' | '`' | '['));
    }
    blocks
}

/// The rules of Simplified Technical English: 20 words in an instruction, 25 in another sentence
#[test]
fn sentences_are_short() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = vec![root.join("README.md")];
    for folder in [docs(), docs().join("cs"), docs().join("de")] {
        files.extend(pages().iter().map(|page| folder.join(page)));
    }
    let mut long = Vec::new();
    for file in files {
        for (is_step, text) in blocks(&read(&file)) {
            let ends = [". ", "? ", "! ", ": "];
            let marked = ends
                .iter()
                .fold(text, |text, end| text.replace(end, &format!("{end}\n")));
            for sentence in marked.lines() {
                let words = sentence
                    .split_whitespace()
                    .filter(|w| w.contains(char::is_alphanumeric))
                    .count();
                if words > if is_step { 20 } else { 25 } {
                    let page = file.strip_prefix(root).unwrap().display();
                    long.push(format!("{page}, {words} words: {sentence}"));
                }
            }
        }
    }
    assert!(long.is_empty(), "{}", long.join("\n"));
}

#[test]
fn guide_is_the_same_in_all_languages() {
    // headings, items of lists, rows of tables, pictures, steps and links
    let shape = |text: &str| {
        let lines = |start: &str| text.lines().filter(|l| l.starts_with(start)).count();
        let steps = text.lines().filter(|l| step(l).is_some()).count();
        (
            ["# ", "## ", "### ", "- ", "|", "!["].map(lines),
            steps,
            text.matches("](").count(),
        )
    };
    for page in pages() {
        let english = shape(&read(&docs().join(&page)));
        for language in OTHERS {
            let other = shape(&read(&docs().join(language).join(&page)));
            assert_eq!(
                other, english,
                "{language}/{page} differs from the English page"
            );
        }
    }
}

#[test]
fn guide_shows_pictures_in_its_own_language() {
    for (folder, language) in [
        (docs(), "en"),
        (docs().join("cs"), "cs"),
        (docs().join("de"), "de"),
    ] {
        for page in pages() {
            let file = folder.join(&page);
            for link in links(&read(&file)).iter().filter(|l| l.ends_with(".webp")) {
                let picture = file.parent().unwrap().join(link);
                assert!(picture.exists(), "{language}/{page}: {link} is missing");
                assert!(
                    link.contains(&format!("images/{language}/")),
                    "{language}/{page}: {link}"
                );
            }
        }
    }
}

/// The user does not want it there; the license needs it only in `data/decoders/README.md`
#[test]
fn jmri_is_not_mentioned() {
    fn texts(folder: &Path, all: &mut Vec<PathBuf>) {
        for file in fs::read_dir(folder).unwrap().map(|f| f.unwrap().path()) {
            if file.is_dir() {
                texts(&file, all);
            } else if file.extension().is_some_and(|e| e == "md" || e == "html") {
                all.push(file);
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut all = vec![root.join("README.md")];
    texts(&docs(), &mut all);
    texts(&root.join("release_notes"), &mut all);
    for file in all {
        assert!(
            !read(&file).to_lowercase().contains("jmri"),
            "{}",
            file.display()
        );
    }
}

#[test]
fn every_page_is_in_the_menu() {
    for folder in [docs(), docs().join("cs"), docs().join("de")] {
        let menu = links(&read(&folder.join("SUMMARY.md")));
        for page in pages() {
            assert!(
                menu.contains(&page),
                "{page} is not in the menu of {}",
                folder.display()
            );
        }
    }
}

#[test]
fn first_pages_have_their_files() {
    for (folder, language) in [
        (docs(), "en"),
        (docs().join("cs"), "cs"),
        (docs().join("de"), "de"),
    ] {
        let page = read(&folder.join("index.html"));
        assert!(page.contains(&format!("<html lang=\"{language}\">")));
        let mut own = 0;
        for link in links(&page) {
            if link.starts_with("https://") || link.starts_with('#') || link.ends_with("index.html")
            {
                continue;
            }
            let file = folder.join(link.replace(".html", ".md"));
            assert!(file.exists(), "{language}: {link} is missing");
            own += usize::from(link.contains(&format!("images/{language}/")));
        }
        assert_eq!(own, 9, "{language} shows pictures in its own language");
    }
}
