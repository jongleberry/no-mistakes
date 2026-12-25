import { read } from "@example/db";
import { readMany } from "./batch";

declare function openPages(): Record<"read", typeof read>;

const listed = { raw: (id: string) => id, item: (id: string) => read(id) };
const batched = { all: readMany };
const pages = openPages();

export async function allowedByCallee(ids: string[], kind: "raw" | "item") {
  for (const id of ids) await listed[kind](id);
}

export async function batchCaller(ids: string[], kind: "raw" | "item") {
  for (const id of ids) await listed[kind](id);
}

export async function batchMember(groups: string[][], kind: "all") {
  for (const ids of groups) await batched[kind](ids);
}

export async function pagedReads(maximum: number, kind: "read") {
  let token;
  for (let attempt = 0; attempt < maximum; attempt++) {
    const page = await pages[kind]({ from: token });
    token = page.next;
    if (!token) break;
  }
}

export async function control(ids: string[], kind: "raw" | "item") {
  for (const id of ids) await listed[kind](id);
}
