import { query } from "@example/db";

export const active = () => query("SELECT 1 FROM pg_stat_activity WHERE datname::text = $1");
