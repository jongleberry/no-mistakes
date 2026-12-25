import { Pool } from "pg";

export const pool = new Pool({ host: "example.invalid" });

export function createPool() {
  return new Pool({ host: "example.invalid" });
}
