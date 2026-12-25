import { serverApi } from "./client";

export { createCategory } from "./categories";
export { getPushSubscriptions } from "./push";

export async function updateProfile() {
  return serverApi.get("/v1/profile");
}
