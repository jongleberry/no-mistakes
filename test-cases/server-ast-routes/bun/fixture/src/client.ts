export async function checkEndpoints() {
  await fetch("/api/health");
  await fetch("/api/users/42");
  await fetch("/api/orders?status=open");
}
