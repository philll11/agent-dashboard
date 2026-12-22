-- The project another one's sessions count with, because both stand for the same folder (ADR 0018):
-- a git worktree's counts with its repository's. Sessions keep the folder they ran in, and reading
-- the history follows this. NULL for a project that counts for itself.
ALTER TABLE projects ADD COLUMN counts_with INTEGER REFERENCES projects (id);

-- Whether the working folder has been looked at for the project it counts with, which happens once,
-- because a worktree may be deleted later.
ALTER TABLE projects ADD COLUMN folder_checked INTEGER NOT NULL DEFAULT 0;
