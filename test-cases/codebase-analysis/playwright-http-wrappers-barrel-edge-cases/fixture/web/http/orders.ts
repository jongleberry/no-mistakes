import { serverApi } from "./client";

export const ordersApi = {
  list: () => serverApi.get("/v1/orders"),
};
