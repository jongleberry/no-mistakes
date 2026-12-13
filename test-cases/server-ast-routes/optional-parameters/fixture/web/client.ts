export async function profiles() {
  return fetch("/api/team/profiles?limit=10&include=team");
}

export async function profileOrders() {
  return fetch("/api/team/profiles/1/orders?include=team");
}

export async function filesRoot() {
  return fetch("/files?download=1");
}
