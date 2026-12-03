export async function profile() {
  return fetch("/api/team/v1/profiles/42?limit=1");
}
