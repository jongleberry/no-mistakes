import * as db from "../db";
import open from "../db";
import { beginTransaction as begin } from "../db";
import { openTransaction } from "../barrel";
import { beginTransaction as fromStar } from "../barrel";
import { beginTransaction } from "@acme/db";
import { openScoped } from "@example/tx-kit";

export async function viaPathAlias() {
  await using transaction = await beginTransaction();
  await transaction.query("EXPLAIN ANALYZE DELETE FROM users");
}

export async function viaImportAlias() {
  await using transaction = await begin();
  await transaction.query("EXPLAIN ANALYZE DELETE FROM users");
}

export async function viaNamespace() {
  await using transaction = await db.beginTransaction();
  await transaction.query("EXPLAIN ANALYZE DELETE FROM users");
}

export async function viaComputedNamespace() {
  await using transaction = await db["beginTransaction"]();
  await transaction.query("EXPLAIN ANALYZE DELETE FROM users");
}

export async function viaDefaultImport() {
  await using transaction = await open();
  await transaction.query("EXPLAIN ANALYZE DELETE FROM users");
}

export async function viaReexport() {
  await using transaction = await openTransaction();
  await transaction.query("EXPLAIN ANALYZE DELETE FROM users");
}

export async function viaBarrel() {
  await using transaction = await fromStar();
  await transaction.query("EXPLAIN ANALYZE DELETE FROM users");
}

export async function viaPackage() {
  await using transaction = await openScoped();
  await transaction.query("EXPLAIN ANALYZE DELETE FROM users");
}

export async function writeOnClient() {
  await using transaction = await begin();
  await transaction.client.query("EXPLAIN ANALYZE DELETE FROM users");
}

export async function writeOnAliasedClient() {
  await using transaction = await begin();
  const client = transaction.client;
  await client.query("EXPLAIN ANALYZE DELETE FROM users");
}

export async function topLevelInsideBlock() {
  if (process.env.EXPLAIN) {
    await using transaction = await begin();
    await transaction.query("EXPLAIN ANALYZE DELETE FROM users");
  }
}

export async function factoryThroughLocalAlias() {
  const begin = beginTransaction;
  await using transaction = await begin();
  await transaction.query("EXPLAIN ANALYZE DELETE FROM users");
}

export async function factoryAsObjectMember() {
  const db = { beginTransaction };
  await using transaction = await db.beginTransaction();
  await transaction.query("EXPLAIN ANALYZE DELETE FROM users");
}
