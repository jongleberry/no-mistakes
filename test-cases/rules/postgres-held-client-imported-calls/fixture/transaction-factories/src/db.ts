import { Pool, type PoolClient } from "pg";

export const pool = new Pool({ host: "orders.example.invalid" });

export interface TxHandle {
  (sql: string, params?: unknown[]): Promise<unknown>;
  query(sql: string, params?: unknown[]): Promise<unknown>;
  commit(): Promise<void>;
  rollback(): Promise<void>;
  release(): void;
  [Symbol.asyncDispose](): Promise<void>;
  [Symbol.dispose](): void;
}

export interface CustomTxHandle {
  (sql: string, params?: unknown[]): Promise<unknown>;
  commit(): Promise<void>;
  finish(): Promise<void>;
  abort(): Promise<void>;
  [Symbol.asyncDispose](): Promise<void>;
}

export async function beginTransaction(): Promise<TxHandle> {
  const client = await pool.connect();
  const run = ((sql: string, params?: unknown[]) => client.query(sql, params)) as TxHandle;
  run.query = (sql: string, params?: unknown[]) => client.query(sql, params);
  run.commit = async () => {
    await client.query("COMMIT");
    client.release();
  };
  run.rollback = async () => {
    await client.query("ROLLBACK");
    client.release();
  };
  run.release = () => client.release();
  run[Symbol.asyncDispose] = async () => client.release();
  run[Symbol.dispose] = () => client.release();
  return run;
}

export async function openCustomTransaction(): Promise<CustomTxHandle> {
  const client = await pool.connect();
  const run = ((sql: string, params?: unknown[]) => client.query(sql, params)) as CustomTxHandle;
  run.commit = async () => {};
  run.finish = async () => {
    await client.query("COMMIT");
    client.release();
  };
  run.abort = async () => {
    await client.query("ROLLBACK");
    client.release();
  };
  run[Symbol.asyncDispose] = async () => client.release();
  return run;
}

export async function borrowClient(target: Pool): Promise<PoolClient> {
  return target.connect();
}

export async function runWithTransaction<T>(
  _options: unknown,
  fn: (query: TxHandle) => Promise<T>,
): Promise<T> {
  const client = await pool.connect();
  const run = ((sql: string, params?: unknown[]) => client.query(sql, params)) as TxHandle;
  try {
    return await fn(run);
  } finally {
    client.release();
  }
}

export async function writeAudit(orderId: string) {
  return pool.query("INSERT INTO order_audit (order_id) VALUES ($1)", [orderId]);
}
