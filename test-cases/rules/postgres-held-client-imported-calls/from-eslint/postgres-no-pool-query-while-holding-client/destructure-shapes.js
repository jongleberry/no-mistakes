import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(id) {
  const client = await pool.connect();
  try {
    const { query: literalQuery } = pool;
    const { "query": quotedQuery } = pool;
    const { ["query"]: dynamicQuery } = pool;
    const { ...rest } = pool;
    const {
      nested: { ...skipped },
      query: namedQuery,
    } = pool;
    const { 1: numbered } = pool;
    const [element] = [pool.query];
    const [...spreadQuery] = [pool.query];
    let rebound = pool.query;
    rebound = client.query;
    const plain = 1;
    await literalQuery("select 1");
    await quotedQuery("select 1");
    await dynamicQuery("select 1");
    await rest();
    await namedQuery("select 1");
    await numbered();
    await element("select 1");
    await spreadQuery("select 1");
    await rebound("select 1");
    await plain();
    return id;
  } finally {
    client.release();
  }
}
