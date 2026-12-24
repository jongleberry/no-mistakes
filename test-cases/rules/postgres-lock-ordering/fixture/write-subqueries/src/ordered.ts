import { query } from "@example/db";

export const updateIn = (ids: string[]) =>
  query(
    "UPDATE jobs SET state = 'done' WHERE id IN (SELECT id FROM jobs WHERE id = ANY($1) ORDER BY id FOR UPDATE)",
    [ids],
  );

export const updateFrom = (ids: string[]) =>
  query(
    `UPDATE jobs SET state = 'done'
     FROM (SELECT id FROM jobs WHERE id = ANY($1) ORDER BY id FOR UPDATE) l
     WHERE jobs.id = l.id`,
    [ids],
  );

export const updateFromJoin = (ids: string[]) =>
  query(
    `UPDATE jobs SET state = q.next_state
     FROM queues q JOIN (SELECT id, queue_id FROM jobs WHERE id = ANY($1) ORDER BY id FOR UPDATE) l ON l.queue_id = q.id
     WHERE jobs.id = l.id`,
    [ids],
  );

export const updateAnyArray = (states: string[]) =>
  query(
    `UPDATE jobs SET state = 'running' WHERE id = ANY(ARRAY(
       SELECT id FROM jobs WHERE state = ANY($1) LIMIT 10 FOR UPDATE SKIP LOCKED
     ))`,
    [states],
  );

export const updateSet = (queue: string, ids: string[]) =>
  query(
    `UPDATE queues SET pending = COALESCE((SELECT sum(l.cost) FROM (
       SELECT cost FROM jobs WHERE id = ANY($2) ORDER BY id FOR UPDATE
     ) l), 0) WHERE id = $1`,
    [queue, ids],
  );

export const deleteIn = (ids: string[]) =>
  query(
    "DELETE FROM jobs WHERE id IN (SELECT id FROM jobs WHERE id = ANY($1) FOR UPDATE SKIP LOCKED)",
    [ids],
  );

export const deleteUsing = (ids: string[]) =>
  query(
    "DELETE FROM jobs USING (SELECT id FROM jobs WHERE id = ANY($1) ORDER BY id FOR UPDATE) l WHERE jobs.id = l.id",
    [ids],
  );

export const insertSelect = (ids: string[]) =>
  query(
    "INSERT INTO job_log (job_id) SELECT id FROM jobs WHERE id = ANY($1) ORDER BY id FOR UPDATE",
    [ids],
  );

export const insertFromSubquery = (ids: string[]) =>
  query(
    "INSERT INTO job_log (job_id) SELECT l.id FROM (SELECT id FROM jobs WHERE id = ANY($1) ORDER BY id FOR UPDATE) l",
    [ids],
  );

export const insertWith = (ids: string[]) =>
  query(
    `INSERT INTO job_log (job_id)
     WITH l AS (SELECT id FROM jobs WHERE id = ANY($1) ORDER BY id FOR UPDATE) SELECT id FROM l`,
    [ids],
  );

export const leadingWith = (queue: string, ids: string[]) =>
  query(
    `WITH q AS (SELECT id FROM queues WHERE id = $1 FOR UPDATE)
     UPDATE jobs SET queue_id = q.id FROM q
     WHERE jobs.id IN (SELECT id FROM jobs WHERE id = ANY($2) ORDER BY id FOR UPDATE)`,
    [queue, ids],
  );

export const writeInWith = (ids: string[]) =>
  query(
    `WITH gone AS (
       DELETE FROM jobs WHERE id IN (SELECT id FROM jobs WHERE id = ANY($1) ORDER BY id FOR UPDATE) RETURNING id
     ) INSERT INTO job_log (job_id) SELECT id FROM gone`,
    [ids],
  );

export const sharedLock = (ids: string[]) =>
  query(
    "INSERT INTO job_log (job_id) SELECT id FROM jobs WHERE id = ANY($1) FOR SHARE",
    [ids],
  );
