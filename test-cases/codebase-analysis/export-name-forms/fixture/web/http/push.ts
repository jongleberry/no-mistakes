import { serverApi } from "./client";

export function getPushSubscriptions() {
  return serverApi.get("/v1/push");
}
