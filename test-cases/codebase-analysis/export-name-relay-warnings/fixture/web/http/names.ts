import { serverApi } from "./client";

export function loadNames() {
  return serverApi.get("/v1/names");
}
