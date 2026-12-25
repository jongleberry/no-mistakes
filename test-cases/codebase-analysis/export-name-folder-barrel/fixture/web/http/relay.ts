import { serverApi } from "./client";

export { loadNames } from "./names";

export async function getProfile() {
  return serverApi.get("/v1/profile");
}

export async function refreshProfile() {
  await getProfile();
}
