import { withTransaction } from "@example/transactions";
import { Pool } from "pg";

const pool = new Pool();

export async function andLeft(url: string) {
  return withTransaction(pool, async () => {
    return fetch(url) && 1;
  });
}

export async function andRight(url: string, ok: boolean) {
  return withTransaction(pool, async () => {
    return ok && fetch(url);
  });
}

export async function orLeft(url: string, fallback: unknown) {
  return withTransaction(pool, async () => {
    return fetch(url) || fallback;
  });
}

export async function coalesceLeft(url: string, fallback: unknown) {
  return withTransaction(pool, async () => {
    return fetch(url) ?? fallback;
  });
}

export async function savedAndLeft(url: string) {
  return withTransaction(pool, async () => {
    const pending = fetch(url);
    return pending && 1;
  });
}

export async function savedAndRight(url: string, ok: boolean) {
  return withTransaction(pool, async () => {
    const pending = fetch(url);
    return ok && pending;
  });
}
