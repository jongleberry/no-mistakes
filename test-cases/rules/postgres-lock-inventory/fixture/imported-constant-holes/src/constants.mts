import { sql } from "@example/db";
export const ACTIVE_LOCKED = sql`active FOR UPDATE`;
export const MAX_PAGE_SIZE = 100;
export const PAGE_SIZE = 50;
export const PLAIN_TEXT = "plain text";
export const DAY_MS = 24 * 60 * 60 * 1000;
export const STATUSES = ["active", "invited"];
export const LIMITS = { page: 50, "per-run": 20 };
export enum Status { Active = "active" }
export const ENABLED = true;
export let threshold = 5;
export const NEGATIVE_OFFSET = -5;
export const ROW_SHAPES = [{ id: 1, name: "a" }];
export const TABLES = { members: "members" };
export const MEMBERS_TABLE = "members";
export const ID_COLUMN = "id";
