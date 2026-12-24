import { Pool } from "pg";

export async function annotated(db: Pool) {
  const client = await db.connect();
  try {
    await db.query("SELECT 1");
  } finally {
    client.release();
  }
}

export async function aliased(db: Pool) {
  const same = db;
  const client = await db.connect();
  try {
    await same.query("SELECT 1");
  } finally {
    client.release();
  }
}

export async function closedOver(db: Pool) {
  const load = async () => db.query("SELECT 1");
  const client = await db.connect();
  try {
    await load();
  } finally {
    client.release();
  }
}
