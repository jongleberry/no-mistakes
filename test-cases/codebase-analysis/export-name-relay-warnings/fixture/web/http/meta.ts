import { serverApi } from "./client";

export async function generateMetadata() {
  await serverApi.get("/v1/meta");
  return { title: "meta" };
}
