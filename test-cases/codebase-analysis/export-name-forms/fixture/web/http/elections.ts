import { serverApi } from "./client";

export type VoteChoice = "yes" | "no";

export function clearVote() {
  return serverApi.get("/v1/election-clear");
}

export function castVote() {
  return serverApi.get("/v1/election-cast");
}
