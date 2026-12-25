import type pg from "pg";
import type * as postgres from "pg";
import type { Pool } from "pg";
import type { Pool as PgPool } from "pg";
import type { Pool as ReExported } from "./types";
import type { Pool as Starred } from "./barrel";
import type { Database } from "./local-reexport";

export async function typeOnly(db: Pool) {
  const client = await db.connect();
  try {
    await db.query("SELECT 1");
  } finally {
    client.release();
  }
}

export async function renamed(db: PgPool) {
  const client = await db.connect();
  try {
    await db.query("SELECT 1");
  } finally {
    client.release();
  }
}

export async function defaultMember(db: pg.Pool) {
  const client = await db.connect();
  try {
    await db.query("SELECT 1");
  } finally {
    client.release();
  }
}

export async function namespaceMember(db: postgres.Pool) {
  const client = await db.connect();
  try {
    await db.query("SELECT 1");
  } finally {
    client.release();
  }
}

export async function reExported(db: ReExported) {
  const client = await db.connect();
  try {
    await db.query("SELECT 1");
  } finally {
    client.release();
  }
}

export async function starred(db: Starred) {
  const client = await db.connect();
  try {
    await db.query("SELECT 1");
  } finally {
    client.release();
  }
}

export async function localReExport(db: Database) {
  const client = await db.connect();
  try {
    await db.query("SELECT 1");
  } finally {
    client.release();
  }
}
