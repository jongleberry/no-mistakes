import { serverApi } from "./client";

export function getAccount() {
  return serverApi.get("/v1/account");
}

export function getPreferences() {
  return Promise.resolve([]);
}
