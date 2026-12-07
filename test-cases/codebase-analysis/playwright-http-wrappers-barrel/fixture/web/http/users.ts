import { serverApi } from "./client";

export const usersApi = {
  list: () => serverApi.get("/v1/users"),
};
