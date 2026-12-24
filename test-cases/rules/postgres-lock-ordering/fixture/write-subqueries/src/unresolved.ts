import { query } from "@example/db";

// EXISTS stops at the first row, so the rows it locks are not known.
export const exists = (queue: string, ids: string[]) =>
  query(
    `UPDATE queues SET state = 'busy' WHERE id = $1
     AND EXISTS (SELECT 1 FROM jobs WHERE id = ANY($2) FOR UPDATE)`,
    [queue, ids],
  );

// The ordered lock is fine, but it does not settle the one in EXISTS.
export const orderedAndExists = (ids: string[], queues: string[]) =>
  query(
    `DELETE FROM jobs WHERE id IN (SELECT id FROM jobs WHERE id = ANY($1) ORDER BY id FOR UPDATE)
     AND NOT EXISTS (SELECT 1 FROM queues WHERE id = ANY($2) FOR UPDATE)`,
    [ids, queues],
  );

export const merge = (ids: string[]) =>
  query(
    `MERGE INTO job_log g USING (SELECT id FROM jobs WHERE id = ANY($1) FOR UPDATE) l ON g.job_id = l.id
     WHEN NOT MATCHED THEN INSERT (job_id) VALUES (l.id)`,
    [ids],
  );

// Neither filter has an IN list, and each can still match many rows.
export const flagFilter = () =>
  query("DELETE FROM jobs WHERE id IN (SELECT id FROM jobs WHERE stale FOR UPDATE)");

export const equalityFilter = (state: string) =>
  query("UPDATE jobs SET state = 'done' WHERE id IN (SELECT id FROM jobs WHERE state = $1 FOR UPDATE)", [state]);

export const noFilter = () =>
  query("INSERT INTO job_log (job_id) SELECT id FROM jobs FOR UPDATE");
