import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

let db;

function init(provider) {
  db = provider.connect();
}

export async function loadOrder(provider) {
  init(provider);
  const client = await pool.connect();
  try {
    await db?.query("select 1");
  } finally {
    client.release();
  }
}

export async function localOpaque(provider) {
  let localDb;
  const client = await pool.connect();
  try {
    localDb = provider.connect();
  } finally {
    await localDb?.query("select 1");
    client.release();
  }
}
