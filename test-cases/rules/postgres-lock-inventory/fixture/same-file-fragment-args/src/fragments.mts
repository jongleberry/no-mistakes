import { sql } from "@example/db";

export const ACTIVE_LOCKED = sql`active FOR UPDATE`;
export const SECOND_LOCKED = sql`second FOR UPDATE`;
export const PLAIN_TAIL = sql`active`;

export let filter: unknown;
({ filter } = { filter: sql`destructured FOR UPDATE` });

export let defaulted: unknown;
({ defaulted = sql`defaulted FOR UPDATE` } = {});
