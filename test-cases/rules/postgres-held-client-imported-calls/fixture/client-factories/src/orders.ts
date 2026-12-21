import { Pool } from "pg";
import {
  courier,
  makeCache,
  makeConstructedCache,
  makeImportedCache,
  makeImportedSql,
  makeNamespaceCache,
  makePreview,
  makeRecursiveCache,
  makeShadowedCache,
  preview,
} from "./clients";

const pool = new Pool();
const localCache = {
  async get(_key: string) {},
};

export async function loadOrder(key: string) {
  const client = await pool.connect();
  try {
    const cache = makeCache();
    const importedCache = makeImportedCache();
    const nsCache = makeNamespaceCache();
    const constructedCache = makeConstructedCache();
    const draft = makePreview();
    const sqlDraft = makeImportedSql();
    const shadowedCache = makeShadowedCache(localCache);
    const recursiveCache = makeRecursiveCache();
    await cache.get(key);
    await importedCache.get(key);
    await nsCache.get(key);
    await constructedCache.get(key);
    await draft.get(key);
    await sqlDraft.get(key);
    await shadowedCache.get(key);
    await recursiveCache.get(key);
    await courier.send(key);
    await preview.send(key);
  } finally {
    client.release();
  }
}
