import { query } from "@example/db";

export const read = () => query("SELECT id FROM jobs WHERE id::text = $1");
