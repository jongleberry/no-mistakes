import { read } from "@example/db";
import { readMany } from "./batch";

type Load = (id: string) => unknown;

const listed = { raw: (id: string) => id, item: (id: string) => read(id) };
const batched = { all: readMany };

export async function allowedByCallee(ids: string[], kind: "raw" | "item") {
  for (const id of ids) await listed[kind](id);
}

export async function batchCaller(ids: string[], table: Record<string, Load>, kind: string) {
  for (const id of ids) await table[kind](id);
}

export async function batchMember(groups: string[][], kind: "all") {
  for (const ids of groups) await batched[kind](ids);
}

export async function pagedReads(maximum: number, table: Record<string, typeof read>, kind: string) {
  let token;
  for (let attempt = 0; attempt < maximum; attempt++) {
    const page = await table[kind]({ from: token });
    token = page.next;
    if (!token) break;
  }
}

export async function control(ids: string[], kind: "raw" | "item") {
  for (const id of ids) await listed[kind](id);
}
