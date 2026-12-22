//! What a search finds: every word of it, in any order and any case, somewhere in what the thing
//! searched is called and the folders it is in.
//!
//! `design/search.json` holds the examples that this and the web dashboard's search are both
//! tested against.

/// A search as typed, ready to look for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Search {
    words: Vec<String>,
}

impl Search {
    /// A search without a word finds everything.
    #[must_use]
    pub fn of(text: &str) -> Self {
        Self {
            words: shown_path(text.trim())
                .to_lowercase()
                .split_whitespace()
                .map(str::to_owned)
                .collect(),
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// Whether every word is somewhere in `names` or `folders`.
    pub fn finds<'a>(
        &self,
        names: impl IntoIterator<Item = &'a str>,
        folders: impl IntoIterator<Item = &'a str>,
    ) -> bool {
        if self.is_empty() {
            return true;
        }
        let texts: Vec<String> = names
            .into_iter()
            .map(str::to_lowercase)
            .chain(
                folders
                    .into_iter()
                    .map(|folder| shown_path(folder).to_lowercase()),
            )
            .collect();
        self.words
            .iter()
            .all(|word| texts.iter().any(|text| text.contains(word)))
    }
}

/// A folder as a search sees it: with forward slashes, and the home folder as `~`, so that the
/// person's own name does not find every project.
#[must_use]
pub fn shown_path(path: &str) -> String {
    let slashed = path.replace('\\', "/");
    let bytes = slashed.as_bytes();
    let drive = if bytes.len() > 1 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        2
    } else {
        0
    };
    let home = ["/home/", "/Users/"]
        .into_iter()
        .find_map(|homes| slashed[drive..].strip_prefix(homes));
    match home {
        Some(rest) => match rest.split_once('/') {
            Some((name, inside)) if !name.is_empty() => format!("~/{inside}"),
            None if !rest.is_empty() => "~".to_owned(),
            _ => slashed,
        },
        None => slashed,
    }
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::{Search, shown_path};

    #[derive(Deserialize)]
    struct Examples {
        projects: Vec<Project>,
        searches: Vec<Example>,
        paths: Vec<(String, String)>,
    }

    #[derive(Deserialize)]
    struct Project {
        name: String,
        path: Option<String>,
        worktrees: Vec<String>,
    }

    #[derive(Deserialize)]
    struct Example {
        search: String,
        finds: Vec<String>,
    }

    fn examples() -> Examples {
        serde_json::from_str(include_str!("../../../design/search.json")).unwrap()
    }

    #[test]
    fn a_search_finds_what_the_shared_examples_say() {
        let Examples {
            projects, searches, ..
        } = examples();
        for Example { search, finds } in searches {
            let found: Vec<&str> = projects
                .iter()
                .filter(|project| {
                    Search::of(&search).finds(
                        [project.name.as_str()],
                        project
                            .path
                            .iter()
                            .chain(&project.worktrees)
                            .map(String::as_str),
                    )
                })
                .map(|project| project.name.as_str())
                .collect();
            assert_eq!(found, finds, "searching for {search:?}");
        }
    }

    #[test]
    fn a_folder_is_shown_as_the_shared_examples_say() {
        for (path, shown) in examples().paths {
            assert_eq!(shown_path(&path), shown);
        }
    }
}
