export function loadMd(name: string) {
  return fetch(`/api/docs/${name}.md`);
}
