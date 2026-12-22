import { beginTransaction } from "@example/db";

const sql = "SELECT id FROM accounts WHERE id = $1";

async function shadowParam(tx: any, sql: string) {
  return tx.query(sql);
}

async function cleanModuleSql(tx: any) {
  return tx.query(sql);
}

async function shadowLet(tx: any, dynamicSql: string) {
  let sql = "SELECT 1";
  sql = dynamicSql;
  return tx.query(sql);
}

async function cleanConstSql(tx: any) {
  const sql = "SELECT id FROM accounts WHERE id = $1";
  return tx.query(sql);
}

async function shadowDynamicConst(tx: any, raw: string) {
  const sql = raw.trim();
  return tx.query(sql);
}

async function cleanTemplateConst(tx: any) {
  const sql = `SELECT id FROM accounts WHERE id = $1`;
  return tx.query(sql);
}

async function nestedShadowOuterParam(tx: any, sql: string) {
  async function inner(q: any) {
    return q.query(sql);
  }
  return inner(tx);
}

async function nestedCleanOuterConst(tx: any) {
  const readSql = "SELECT id FROM accounts WHERE id = $1";
  async function inner(q: any) {
    return q.query(readSql);
  }
  return inner(tx);
}

function shadowBoolean(tx: any, Boolean: (value: any) => boolean) {
  return Boolean(tx);
}

function cleanBoolean(tx: any) {
  return Boolean(tx);
}

export async function run(
  lockSql: string,
  inspect: (value: any) => boolean,
) {
  await using tx = await beginTransaction();
  await cleanModuleSql(tx);
  await cleanConstSql(tx);
  await cleanTemplateConst(tx);
  await nestedCleanOuterConst(tx);
  cleanBoolean(tx);
  await shadowParam(tx, lockSql);
  await shadowLet(tx, lockSql);
  await shadowDynamicConst(tx, lockSql);
  await nestedShadowOuterParam(tx, lockSql);
  shadowBoolean(tx, inspect);
}
