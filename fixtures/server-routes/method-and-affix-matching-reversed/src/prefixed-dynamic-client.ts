export function loadPrefixed(name: string) {
  return fetch(`/api/docs/prefixed/v-${name}`);
}
