import { serverApi } from "./client";

export const shadowedApi = {
  list: () => serverApi.get("/v1/shadowed"),
};
