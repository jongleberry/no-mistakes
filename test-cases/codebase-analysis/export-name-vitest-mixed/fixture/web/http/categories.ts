import { serverApi } from "./client";

export function createCategory() {
  return serverApi.get("/v1/category");
}
