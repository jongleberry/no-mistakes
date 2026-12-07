import type { Pool } from "pg";
import { cycleA } from "./cycle-a";

export async function cycleB(db: Pool, depth: number): Promise<number> {
  if (depth <= 0) return 0;
  return cycleA(db, depth - 1);
}
