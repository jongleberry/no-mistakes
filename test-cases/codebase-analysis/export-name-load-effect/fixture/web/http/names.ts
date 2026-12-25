import { serverApi } from "./client";

void serverApi.get("/v1/limits");

export function loadNames() {
  return serverApi.get("/v1/names");
}
