import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(id) {
  const holder = { pool: new Pool({ host: "example.invalid" }) };
  const client = await holder.pool.connect();
  try {
    return await holder.pool.query("select id from orders where id = $1", [id]);
  } finally {
    client.release();
  }
}

export async function boxed() {
  const client = await pool.connect();
  try {
    return await { pool }.pool.query("select 1");
  } finally {
    client.release();
  }
}

export async function quoted() {
  const client = await pool.connect();
  try {
    return await { 1: 1, "pool": pool }.pool.query("select 1");
  } finally {
    client.release();
  }
}

export async function spread(extra) {
  const holder = { ...extra };
  const client = await pool.connect();
  try {
    return await holder.pool.query("select 1");
  } finally {
    client.release();
  }
}

export async function duplicated() {
  const holder = {
    pool: new Pool({ host: "example.invalid" }),
    pool: new Pool({ host: "example.invalid" }),
  };
  const client = await pool.connect();
  try {
    return await holder.pool.query("select 1");
  } finally {
    client.release();
  }
}
