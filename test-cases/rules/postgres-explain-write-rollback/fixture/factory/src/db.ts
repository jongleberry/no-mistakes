import { Pool, type PoolClient } from "pg";

const pool = new Pool();

export interface Transaction {
  (sql: string): Promise<unknown>;
  query(sql: string): Promise<unknown>;
  client: PoolClient;
  commit(): Promise<void>;
  rollback(): Promise<void>;
  finish(): Promise<void>;
  [Symbol.asyncDispose](): Promise<void>;
}

async function open(): Promise<Transaction> {
  const client = await pool.connect();
  await client.query("BEGIN");
  const run = ((sql: string) => client.query(sql)) as Transaction;
  run.query = run;
  run.client = client;
  run.commit = async () => void (await client.query("COMMIT"));
  run.rollback = async () => void (await client.query("ROLLBACK"));
  run.finish = run.commit;
  run[Symbol.asyncDispose] = async () => {
    await client.query("ROLLBACK");
    client.release();
  };
  return run;
}

/** Disposing the handle rolls back. */
export async function beginTransaction(): Promise<Transaction> {
  return open();
}

/** Disposing the handle is not declared to roll back. */
export async function beginHeld(): Promise<Transaction> {
  return open();
}

/** An executor factory that is not a configured transaction factory. */
export async function beginUnlisted(): Promise<Transaction> {
  return open();
}

export default async function openDefault() {
  return beginTransaction();
}

/** Configured twice, under two names, with settings that disagree. */
export async function beginTwice() {
  return beginTransaction();
}

export { beginTwice as beginAgain };
