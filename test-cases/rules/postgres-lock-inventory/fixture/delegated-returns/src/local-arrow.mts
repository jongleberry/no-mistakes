import { sql } from "@example/db";

const ACTIVE_LOCKED = sql`a = 1 FOR UPDATE`;

const inner = () => ACTIVE_LOCKED;
export const pick = () => inner();
