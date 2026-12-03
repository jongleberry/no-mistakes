import { serverApi as client } from "./client";

export async function loadWithMultipleSegments() {
  await client.get<string>("/api/profiles/42/orders");
  await client.get<string>("/api/team/profiles/42/orders");
  await client.get<string>("/api/archives/docs/readme");
  await client.get<string>("/api/assets/docs/readme?raw=true");
  await client.get<string>("/api/users/42/orders");
}
