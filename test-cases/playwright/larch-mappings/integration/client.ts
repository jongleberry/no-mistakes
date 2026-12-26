export function loadList(path: string) {
  return fetch(new URL(path, 'https://larch.example'));
}
