import { serverApi } from "./client";

export const getStamps = function loadStamps() {
  return serverApi.get("/v1/stamps");
};

export const stampPreview = "Commemorative";
