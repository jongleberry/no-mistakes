import type { Pool } from "pg";
import { cycleB } from "./cycle-b";

export async function cycleA(db: Pool, depth: number): Promise<number> {
  if (depth <= 0) return 0;
  return cycleB(db, depth - 1);
}
