import { serverApi as client } from "./client";

export async function loadWithoutSegments() {
  await client.get<string>("/api/profiles?expand=true#profile");
  await client.get<string>("/api/team/profiles");
  await client.get<string>("/api/archives");
  await client.get<string>("/api/assets");
  await client.get<string>("/api/users");
}
