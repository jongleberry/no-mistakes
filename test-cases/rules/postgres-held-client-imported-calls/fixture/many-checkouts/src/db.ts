import { Pool } from "pg";

export const pool = new Pool({ host: "orders.example.invalid" });
export const auditPool = new Pool({ host: "audit.example.invalid" });
