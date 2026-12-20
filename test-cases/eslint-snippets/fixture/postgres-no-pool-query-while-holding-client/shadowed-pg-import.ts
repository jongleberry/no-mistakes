import { Pool } from "pg";
import pg = require("pg");
import * as pgNamespace from "pg";
import pgDefault from "pg";

interface FakePoolLike {
  connect(): Promise<{ release(): void }>;
  query(sql: string): Promise<void>;
}

interface FakePg {
  Pool: new () => FakePoolLike;
}

export async function shadowedImportEqualsParam(pg: FakePg) {
  const pool = new pg.Pool();
  const client = await pool.connect();
  await pool.query("select 1");
  client.release();
}

export async function shadowedNamedPoolParam(Pool: new () => FakePoolLike) {
  const pool = new Pool();
  const client = await pool.connect();
  await pool.query("select 1");
  client.release();
}

export async function shadowedNamespaceParam(pgNamespace: FakePg) {
  const pool = new pgNamespace.Pool();
  const client = await pool.connect();
  await pool.query("select 1");
  client.release();
}

export async function shadowedDefaultParam(pgDefault: FakePg) {
  const pool = new pgDefault.Pool();
  const client = await pool.connect();
  await pool.query("select 1");
  client.release();
}

export async function shadowedLocalBinding(FakePool: new () => FakePoolLike) {
  const pg = { Pool: FakePool };
  const pool = new pg.Pool();
  const client = await pool.connect();
  await pool.query("select 1");
  client.release();
}

export async function useTopLevelImports() {
  void Pool;
  void pg;
  void pgNamespace;
  void pgDefault;
}
