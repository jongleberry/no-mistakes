import { serverApi } from "./client";

export default function loadDefaultOnly() {
  return serverApi.get("/v1/default-only");
}
