export function loadNote(name: string) {
  return fetch(`/api/notes/${name}`);
}
