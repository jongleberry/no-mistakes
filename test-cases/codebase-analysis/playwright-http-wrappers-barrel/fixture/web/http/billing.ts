import { serverApi } from "./client";

export const billingApi = {
  list: () => serverApi.get("/v1/billing"),
};
