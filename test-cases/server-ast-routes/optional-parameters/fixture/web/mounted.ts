export async function profiles() {
  return fetch("/api/members/profiles?lang=en");
}
