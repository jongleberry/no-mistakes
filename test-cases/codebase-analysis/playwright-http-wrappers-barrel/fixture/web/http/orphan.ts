import { serverApi } from "./client";

export const orphanApi = {
  list: () => serverApi.get("/v1/orphan"),
};
