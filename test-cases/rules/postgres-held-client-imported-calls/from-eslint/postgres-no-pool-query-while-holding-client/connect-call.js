import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder() {
  const connect = pool.connect;
  const client = await connect.call(pool);
  try {
    return await pool.query("select 1");
  } finally {
    client.release();
  }
}

export async function direct() {
  const client = await pool.connect.call(pool);
  try {
    return await pool.query("select 1");
  } finally {
    client.release();
  }
}

export async function missing() {
  const connect = pool.connect;
  const client = await connect.call();
  try {
    return await pool.query("select 1");
  } finally {
    client.release();
  }
}

export async function spread(args) {
  const connect = pool.connect;
  const client = await pool.connect();
  try {
    return await connect.call(...args);
  } finally {
    client.release();
  }
}
