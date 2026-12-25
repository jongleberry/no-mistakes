import { createCategory } from "./categories";
import { serverApi } from "./client";

export { createCategory };
export { getPushSubscriptions } from "./push";

export async function updateProfileCalling() {
  await createCategory();
  return serverApi.get("/v1/profile-calls");
}
