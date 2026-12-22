//! Git worktrees: which folder of a repository's main checkout a worktree's folder stands for, so
//! that a worktree's sessions count with their repository (ADR 0018).
//!
//! It reads the small files git keeps and never runs git, so it needs no git on the machine and
//! runs nothing a repository's configuration names.

use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf};

/// Where worktrees are kept inside their repository: Claude Code's own place, and the common one.
/// A worktree there is known by its place even once it is deleted.
const CLAUDE_CODE_PLACE: [&str; 2] = [".claude", "worktrees"];
const COMMON_PLACE: [&str; 1] = [".worktrees"];

/// The most of a `.git` or `commondir` file that is read; either holds one path.
const LONGEST_FILE: u64 = 64 * 1024;

/// How many worktrees kept inside one another are followed.
const DEEPEST: usize = 4;

/// The folder whose project the sessions of `folder` count with, when that is not `folder` itself:
/// the main checkout's for a git worktree, and always with a capital drive letter, since `c:\code`
/// and `C:\code` are one folder on Windows and an agent may record either.
#[must_use]
pub fn counts_with(folder: &str) -> Option<String> {
    let main = main_checkout(folder);
    capital_drive(main.as_deref().unwrap_or(folder)).or(main)
}

/// `folder` with a capital drive letter, when it has a small one.
#[must_use]
pub fn capital_drive(folder: &str) -> Option<String> {
    match folder.as_bytes() {
        [drive @ b'a'..=b'z', b':', b'\\' | b'/', ..] => {
            let drive = char::from(drive.to_ascii_uppercase());
            Some(format!("{drive}{}", &folder[1..]))
        }
        _ => None,
    }
}

/// The folder of the main checkout that `folder` stands for, when `folder` is in a git worktree:
/// the repository's own folder, or the same folder inside it. `None` for a folder that is in no
/// worktree, or whose repository cannot be told.
fn main_checkout(folder: &str) -> Option<String> {
    let mut found = None;
    for _ in 0..DEEPEST {
        let from = found.as_deref().unwrap_or(folder);
        match one_step(from) {
            Some(next) if next != from => found = Some(next),
            _ => break,
        }
    }
    found
}

/// As [`main_checkout`], but the repository found may itself be a worktree of another.
fn one_step(folder: &str) -> Option<String> {
    let path = Path::new(folder);
    // A path of another system, such as WSL's seen from Windows, names nothing on this one.
    if path.is_absolute()
        && let Some(repository) = path.ancestors().find(|up| up.join(".git").exists())
    {
        let inside = path.strip_prefix(repository).ok()?;
        if let Some(main) = main_folder(repository) {
            return joined(&main, inside);
        }
        return past(inside, &CLAUDE_CODE_PLACE)
            .or_else(|| past(inside, &COMMON_PLACE))
            .and_then(|rest| joined(repository, &rest));
    }
    by_name(folder)
}

/// The main checkout of the linked worktree at `worktree`, whose `.git` is a file that names the
/// worktree's own folder in the repository's `.git/worktrees`. `None` for a main checkout, whose
/// `.git` is a folder, and for a submodule, which is a repository of its own.
///
/// A bare repository has no main checkout, so its worktrees stand for the repository's folder.
fn main_folder(worktree: &Path) -> Option<PathBuf> {
    let file = worktree.join(".git");
    if !file.is_file() {
        return None;
    }
    let text = read_small(&file)?;
    let named = Path::new(text.trim().strip_prefix("gitdir:")?.trim());
    // A rooted path without a drive is another system's, as when WSL's git made the worktree.
    if named.has_root() && !named.is_absolute() {
        return None;
    }
    let own = lexical(&worktree.join(named));
    let common = match read_small(&own.join("commondir")) {
        Some(common) => lexical(&own.join(common.trim())),
        // Git has forgotten the worktree, but its `.git` file still says whose it was.
        None => own
            .parent()
            .filter(|parent| parent.file_name().is_some_and(|name| name == "worktrees"))?
            .parent()?
            .to_owned(),
    };
    if !common.is_dir() {
        return None;
    }
    let hidden = common
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with('.'));
    if hidden {
        common.parent().map(Path::to_owned)
    } else {
        Some(common)
    }
}

/// What follows the worktree's name in `inside`, a path relative to the repository, when the
/// worktree is kept in `place`.
fn past(inside: &Path, place: &[&str]) -> Option<PathBuf> {
    let mut components = inside.components();
    for name in place {
        if components.next()?.as_os_str() != *name {
            return None;
        }
    }
    components.next()?;
    Some(components.as_path().to_owned())
}

/// The repository's folder for a worktree in Claude Code's own place, from the path alone, for a
/// folder this machine cannot look into. The common place says too little for that: such a folder
/// is also kept beside repositories.
fn by_name(folder: &str) -> Option<String> {
    let windows = !folder.starts_with('/');
    let slashed = if windows {
        folder.replace('\\', "/")
    } else {
        folder.to_owned()
    };
    let place = format!("/{}/", CLAUDE_CODE_PLACE.join("/"));
    let at = slashed.find(&place).filter(|at| *at > 0)?;
    let named = &slashed[at + place.len()..];
    let (name, _) = named.split_once('/').unwrap_or((named, ""));
    if name.is_empty() {
        return None;
    }
    // Replacing one ASCII character by another keeps every byte's place.
    let rest = &folder[at + place.len() + name.len()..];
    Some(format!("{}{rest}", &folder[..at]))
}

fn joined(folder: &Path, inside: &Path) -> Option<String> {
    // Joining an empty path would add a separator at the end.
    let path = if inside.as_os_str().is_empty() {
        folder.to_owned()
    } else {
        folder.join(inside)
    };
    path.to_str().map(str::to_owned)
}

/// `path` with this system's separators, and without `.` and `..`.
fn lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

fn read_small(path: &Path) -> Option<String> {
    if !fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let mut text = String::new();
    File::open(path)
        .ok()?
        .take(LONGEST_FILE)
        .read_to_string(&mut text)
        .ok()?;
    Some(text)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::{counts_with, main_checkout};

    /// A folder with a repository `app` in it, as `git init` leaves it.
    struct Folder {
        dir: tempfile::TempDir,
    }

    impl Folder {
        fn new() -> Self {
            let folder = Self {
                dir: tempfile::tempdir().unwrap(),
            };
            fs::create_dir_all(folder.at("app/.git")).unwrap();
            folder
        }

        fn at(&self, path: &str) -> PathBuf {
            path.split('/')
                .fold(self.dir.path().to_owned(), |at, part| at.join(part))
        }

        /// Adds a worktree at `path` to the repository whose `.git` folder is `git`, as
        /// `git worktree add` does.
        fn worktree(&self, path: &str, git: &str) -> PathBuf {
            let worktree = self.at(path);
            let name = worktree.file_name().unwrap();
            let own = self.at(git).join("worktrees").join(name);
            fs::create_dir_all(&worktree).unwrap();
            fs::create_dir_all(&own).unwrap();
            // Git writes forward slashes on every system.
            let named = own.to_str().unwrap().replace('\\', "/");
            fs::write(worktree.join(".git"), format!("gitdir: {named}\n")).unwrap();
            fs::write(own.join("commondir"), "../..\n").unwrap();
            worktree
        }
    }

    fn main_of(folder: &Path) -> Option<PathBuf> {
        main_checkout(folder.to_str().unwrap()).map(PathBuf::from)
    }

    #[test]
    fn a_folder_counts_with_the_one_of_a_capital_drive_letter() {
        for (folder, with) in [
            (r"c:\code\app", Some(r"C:\code\app")),
            ("c:/code/app", Some("C:/code/app")),
            (r"C:\code\app", None),
            ("/home/ada/code", None),
            ("c:relative", None),
            ("", None),
            (r"c:\code\app\.claude\worktrees\fix", Some(r"C:\code\app")),
            (r"C:\code\app\.claude\worktrees\fix", Some(r"C:\code\app")),
        ] {
            assert_eq!(counts_with(folder).as_deref(), with, "{folder}");
        }
    }

    #[test]
    fn a_worktree_stands_for_its_repository_wherever_it_is() {
        let folder = Folder::new();
        for place in [
            "app/.claude/worktrees/fix",
            "app/.worktrees/fix",
            ".worktrees/fix",
        ] {
            let worktree = folder.worktree(place, "app/.git");
            assert_eq!(main_of(&worktree), Some(folder.at("app")), "{place}");
        }
    }

    #[test]
    fn a_folder_inside_a_worktree_stands_for_the_same_folder_of_the_repository() {
        let folder = Folder::new();
        let worktree = folder.worktree(".worktrees/fix", "app/.git");
        let inside = worktree.join("apps").join("web");
        // It counts there whether or not the main checkout has the folder.
        assert_eq!(main_of(&inside), Some(folder.at("app/apps/web")));
    }

    #[test]
    fn a_deleted_worktree_is_known_by_its_place_in_the_repository() {
        let folder = Folder::new();
        for place in ["app/.claude/worktrees/fix", "app/.worktrees/fix"] {
            assert_eq!(
                main_of(&folder.at(place)),
                Some(folder.at("app")),
                "{place}"
            );
        }
        // What deleting it left behind does not hide it.
        fs::create_dir_all(folder.at("app/.worktrees/fix/node_modules")).unwrap();
        assert_eq!(
            main_of(&folder.at("app/.worktrees/fix/apps")),
            Some(folder.at("app/apps"))
        );
    }

    #[test]
    fn a_deleted_worktree_beside_its_repository_stays_a_project_of_its_own() {
        let folder = Folder::new();
        assert_eq!(main_of(&folder.at(".worktrees/fix")), None);
    }

    #[test]
    fn a_worktree_git_has_forgotten_still_names_its_repository() {
        let folder = Folder::new();
        let worktree = folder.worktree(".worktrees/fix", "app/.git");
        fs::remove_dir_all(folder.at("app/.git/worktrees")).unwrap();
        assert_eq!(main_of(&worktree), Some(folder.at("app")));

        fs::remove_dir_all(folder.at("app")).unwrap();
        assert_eq!(main_of(&worktree), None);
    }

    #[test]
    fn a_repository_and_a_submodule_are_projects_of_their_own() {
        let folder = Folder::new();
        assert_eq!(main_of(&folder.at("app")), None);
        assert_eq!(main_of(&folder.at("app/apps/web")), None);
        // The folder worktrees are kept in is no worktree.
        assert_eq!(main_of(&folder.at("app/.worktrees")), None);

        let submodule = folder.at("app/vendor/lib");
        fs::create_dir_all(&submodule).unwrap();
        fs::create_dir_all(folder.at("app/.git/modules/lib")).unwrap();
        fs::write(submodule.join(".git"), "gitdir: ../../.git/modules/lib\n").unwrap();
        assert_eq!(main_of(&submodule), None);
    }

    #[test]
    fn a_bare_repositorys_worktrees_stand_for_its_folder() {
        let folder = Folder::new();
        fs::create_dir_all(folder.at("site.git")).unwrap();
        fs::create_dir_all(folder.at("docs/.bare")).unwrap();
        let site = folder.worktree("trees/main", "site.git");
        let docs = folder.worktree("docs/main", "docs/.bare");
        assert_eq!(main_of(&site), Some(folder.at("site.git")));
        assert_eq!(main_of(&docs), Some(folder.at("docs")));
    }

    #[test]
    fn a_worktree_kept_in_another_leads_to_the_repository() {
        let folder = Folder::new();
        folder.worktree(".worktrees/fix", "app/.git");
        assert_eq!(
            main_of(&folder.at(".worktrees/fix/.claude/worktrees/try")),
            Some(folder.at("app"))
        );
    }

    #[test]
    fn a_folder_out_of_reach_is_known_by_claude_codes_place_alone() {
        for (worktree, main) in [
            ("/home/ada/app/.claude/worktrees/fix", "/home/ada/app"),
            (
                "/home/ada/app/.claude/worktrees/fix/apps/web",
                "/home/ada/app/apps/web",
            ),
            (r"Q:\code\app\.claude\worktrees\fix", r"Q:\code\app"),
            (
                r"Q:\code\app\.claude\worktrees\fix\apps",
                r"Q:\code\app\apps",
            ),
        ] {
            assert_eq!(main_checkout(worktree).as_deref(), Some(main));
        }
        for folder in [
            "/home/ada/app",
            "/home/ada/app/.claude/worktrees",
            "/home/ada/app/.claude/worktrees/",
            "/home/ada/.worktrees/fix",
            r"Q:\code\.worktrees\fix",
            "",
        ] {
            assert_eq!(main_checkout(folder), None, "{folder}");
        }
    }
}
