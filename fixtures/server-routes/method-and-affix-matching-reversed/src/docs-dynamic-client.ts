export function loadDoc(name: string) {
  return fetch(`/api/docs/${name}`);
}
