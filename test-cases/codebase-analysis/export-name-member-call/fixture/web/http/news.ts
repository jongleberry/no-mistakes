import { serverApi } from "./client";

function cache<T>(fn: T): T {
  return fn;
}

export const getNews = cache(async () => serverApi.get("/v1/news"));

export function getDigest() {
  return "digest";
}
