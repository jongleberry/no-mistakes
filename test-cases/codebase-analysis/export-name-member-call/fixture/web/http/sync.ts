import { serverApi } from "./client";

const store = {
  subscribe(listener: () => Promise<unknown>) {
    return listener;
  },
};

export const stopSync = store.subscribe(async () => serverApi.get("/v1/sync"));

export function useTotals() {
  return serverApi.get("/v1/totals");
}
