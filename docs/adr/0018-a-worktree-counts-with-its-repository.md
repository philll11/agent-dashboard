# A git worktree counts with its repository

A project is the folder a session ran in, so a session in a git worktree would be a project of its own, and one repository's cost would be spread over as many projects as it has had worktrees.
Coding agents make this common: Claude Code [starts a session in a worktree](https://code.claude.com/docs/en/worktrees) under `.claude/worktrees` in the repository, and people keep worktrees of their own beside it.
A git worktree therefore counts with its repository's main checkout, and a folder inside a worktree with the same folder of the main checkout: `<worktree>/apps/web` with `<repository>/apps/web`.

A worktree is recognised in one of two ways, by reading files and never by running git:

- **By what git keeps.**
  The nearest `.git` above the folder is a file naming a folder that holds a `commondir`, which leads to the repository ([gitrepository-layout](https://git-scm.com/docs/gitrepository-layout)).
  A submodule's folder holds no `commondir`, so a submodule is a project of its own.
- **By where it is**, which also recognises a worktree that is gone: in `.claude/worktrees` of a folder, or in `.worktrees` of a folder that holds a `.git`.

Any other folder is a project of its own.
Nothing is guessed from a folder's name or its branch, because a wrong guess would move cost to a project it was not spent on without a sign of it.

A folder on Windows is one project whatever the case of its drive letter.
Agents record both `c:\code\app` and `C:\code\app`, depending on how they were started, and Windows takes them for the same folder, so the first counts with the second.
Claude Code can also keep one folder's transcripts under both `c--code-app` and `C--code-app`, which count together the same way.
Either is that project's own folder and is not shown as a worktree.

A session keeps the folder it ran in, and the folder's project names the one it counts with; readers follow that when they add up.
Ingest looks at each folder once, so a worktree recognised while it exists stays with its repository after it is removed, and an upgraded history is regrouped by the first ingest.
Each surface names the worktree beside the project, so what a worktree cost can still be read from its sessions.

## Considered options

- **Rewriting each session's project** would leave nothing that says where the session ran, which its transcript's folder and the latest session in VS Code's open folder both need, and could not be undone.
- **Asking git** (`git worktree list`) would need git installed and on the path of a desktop app, start a process per folder, and know nothing of a worktree that is gone.
- **Grouping by the repository's remote** would join two clones that a person keeps apart, and leave out a repository without a remote.
- **Joining a folder inside a repository to the repository** would hide the parts of a monorepo, which are projects a person looks for.

- **Joining folders that differ in the case of any letter** could join two folders, because Windows lets a folder tell names apart by case, as WSL's do.

## Consequences

- A worktree kept outside its repository and removed before the history first held it is a project of its own.
- A filter remembered with a worktree's id applies to its repository.
- An older version reads an upgraded history with each worktree as a project of its own, and records nothing new until it is updated.
