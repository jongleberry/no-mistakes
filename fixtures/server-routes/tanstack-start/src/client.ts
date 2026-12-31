export async function loadAll() {
  await fetch("/api/health");
  await fetch("/api/auth/callback/github");
  await fetch("/api/items/42");
  await fetch("/.well-known/oauth-protected-resource");
}
