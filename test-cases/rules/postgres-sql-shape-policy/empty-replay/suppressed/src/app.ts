import { query } from "@example/db";

export const read = () => query("SELECT id FROM jobs WHERE updated_at > $1 ORDER BY updated_at LIMIT 100");
