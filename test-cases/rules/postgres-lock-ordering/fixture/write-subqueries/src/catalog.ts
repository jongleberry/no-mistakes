import { query } from "@example/db";

// The primary key bounds the lock to one row, so the state list is only a filter.
export const oneRowByKey = (id: string) =>
  query(
    `UPDATE jobs SET state = 'done' WHERE id IN (
       SELECT id FROM jobs WHERE id = $1 AND state IN ('queued', 'running') FOR UPDATE
     )`,
    [id],
  );

// This order is not the order of a unique key.
export const otherOrder = (ids: string[]) =>
  query(
    "DELETE FROM jobs WHERE id IN (SELECT id FROM jobs WHERE id = ANY($1) ORDER BY state FOR UPDATE)",
    [ids],
  );

// Only the catalog proves that this lock takes one row.
export const oneRow = (id: string) =>
  query("DELETE FROM jobs WHERE id = (SELECT id FROM jobs WHERE id = $1 FOR UPDATE)", [id]);

// No IN list, so the order is not judged, but only an order by a unique key proves it safe.
export const staleByState = () =>
  query("DELETE FROM jobs WHERE id IN (SELECT id FROM jobs WHERE stale ORDER BY state FOR UPDATE)");

export const staleById = () =>
  query("DELETE FROM jobs WHERE id IN (SELECT id FROM jobs WHERE stale ORDER BY id FOR UPDATE)");
