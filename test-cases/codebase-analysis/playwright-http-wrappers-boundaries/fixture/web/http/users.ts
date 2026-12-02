import { serverApi as client } from "./client";

export async function loadUsers() {
  await client["get"]<string>("/api/users/42");
  await client.get<string>("/api/items/42/orders");
  await client.get<string>("/api/files/docs/readme");
  return fetch("/api/native-only");
}
