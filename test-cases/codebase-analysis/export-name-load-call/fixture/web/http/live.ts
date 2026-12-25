import { serverApi } from "./client";

const IDS = ["one"];
export const listed = IDS.map(async () => serverApi.get("/v1/live"));

export function heading() {
  return "heading";
}
