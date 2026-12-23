import { sql } from "@example/db";

const month = sql`2024`;
export const suffixed = sql`SELECT * FROM events_${month}`;
export const prefixed = sql`SELECT * FROM ${month}_events`;
export const middle = sql`SELECT * FROM events_${month}_raw`;
export const dotted = sql`SELECT * FROM public.${month}`;
export const quoted = sql`SELECT * FROM "events_${month}"`;

const nothing = sql``;
export const emptied = sql`SELECT * FROM items${nothing}`;
const where = sql` WHERE id = ${1}`;
export const spaced = sql`SELECT * FROM tags${where}`;

const head = sql`SELECT * `;
export const led = sql`${head}FROM items`;
export const emptyBetween = sql`SELECT * FROM events_${nothing}_raw`;
export const maybe = sql`SELECT * FROM events_${1 > 0 ? where : nothing}`;
export const maybeBetween = sql`SELECT * FROM events_${1 > 0 ? where : nothing}_raw`;
export const either = sql`SELECT * FROM events_${1 > 0 ? where : month}`;
const tail = sql`FROM items`;
export const gluedTail = sql`SELECT * FROM events_${tail}`;
