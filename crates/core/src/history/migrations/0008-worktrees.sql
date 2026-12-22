-- The project a git worktree's project counts with: its repository's (ADR 0018). Sessions keep the
-- folder they ran in, and reading the history follows this to the repository. NULL for a project
-- that is no worktree.
ALTER TABLE projects ADD COLUMN repository INTEGER REFERENCES projects (id);

-- Whether the working folder has been looked at for a worktree, which happens once, because the
-- folder may be deleted later.
ALTER TABLE projects ADD COLUMN worktree_checked INTEGER NOT NULL DEFAULT 0;
