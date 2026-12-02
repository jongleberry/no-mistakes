import { serverApi as client } from "./client";

export async function loadWithOneSegment() {
  await client.get<string>("/api/profiles/42");
  await client.get<string>("/api/team/v1/profiles/42");
  await client.get<string>("/api/archives/docs");
  await client.get<string>("/api/assets/docs");
  await client.get<string>("/api/users/42");
}
