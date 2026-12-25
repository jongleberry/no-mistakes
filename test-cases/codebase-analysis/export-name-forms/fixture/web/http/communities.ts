import { cache } from "react";
import { serverApi } from "./client";

export const getCommunity = cache(async () => serverApi.get("/v1/community"));

export const getCommunityNews = cache(async () =>
  serverApi.get("/v1/community-news"),
);

function withLog<T>(load: () => T): T {
  return load();
}

export const getWrapped = withLog(async () => serverApi.get("/v1/wrapped"));
