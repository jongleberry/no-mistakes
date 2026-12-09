import { serverApi } from "./client";

export function getChainBase() {
  return serverApi.get("/v1/chain");
}

export function getChainWrapper() {
  return getChainBase();
}
