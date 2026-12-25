import { cache } from "react";

export const getNews = cache(async () => fetch("/v1/news"));

export function Page() {
  const ids = ["a"];
  const rows = ids.map(async () => fetch("/v1/rows"));
  return rows;
}
