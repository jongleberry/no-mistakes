export async function fetchConstHealth() {
  await fetch("/api/const-health");
  await fetch("/api/mutable-health");
}
