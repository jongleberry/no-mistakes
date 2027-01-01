export function loadTxt(name: string) {
  return fetch(`/api/docs/${name}.txt`);
}
