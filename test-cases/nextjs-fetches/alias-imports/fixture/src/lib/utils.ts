export function used() {
  return fetch("/api/used");
}

export function unused() {
  return fetch("/api/unused");
}
