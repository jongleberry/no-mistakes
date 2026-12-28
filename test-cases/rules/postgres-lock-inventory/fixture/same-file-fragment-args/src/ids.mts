import { sql } from "@example/db";

export const toId = (x: string): number => Number(x);

export const ids = {
  format(x: string): string {
    return x.trim();
  },
};

export function locking() {
  return sql`members.id = 1 FOR UPDATE`;
}

export function scalarBranch(on: boolean, x: string): string {
  if (on) return x.trim();
  return String(x);
}

export function branchLock(on: boolean) {
  if (on) return sql`members.id = 2 FOR UPDATE`;
  return "";
}
