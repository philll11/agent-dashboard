// What a search finds: every word of it, in any order and any case, somewhere in what the thing
// searched is called and the folders it is in. design/search.json holds the examples that this and
// the server's search are both tested against.

/** A folder as a search sees it: with forward slashes, and the home folder as `~`, so that the
 * person's own name does not find every project. */
export function shownPath(path: string): string {
  return path.replaceAll("\\", "/").replace(/^([A-Za-z]:)?\/(home|Users)\/[^/]+(?=\/|$)/, "~");
}

/** Whether `search` finds something with these `names` in these `folders`; a search without a word
 * finds everything. */
export function finds(
  search: string,
  names: readonly string[],
  folders: readonly (string | null | undefined)[],
): boolean {
  const words = shownPath(search.trim())
    .toLowerCase()
    .split(/\s+/)
    .filter((word) => word !== "");
  const texts = [...names, ...folders.flatMap((folder) => (folder ? [shownPath(folder)] : []))].map(
    (text) => text.toLowerCase(),
  );
  return words.every((word) => texts.some((text) => text.includes(word)));
}
