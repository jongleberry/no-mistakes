import { pool } from "./db";

export async function switchSharedScope(other: any) {
  const client = await pool.connect();
  var alias = client;
  switch (0) {
    case 0:
      const { alias } = other;
    case 1:
      alias.release();
      await pool.query("select 'switch-shadowed'");
      break;
  }
  client.release();
}


export async function switchUnmodifiedAlias() {
  const client = await pool.connect();
  var alias = client;
  switch (0) {
    case 0:
      ;
    case 1:
      alias.release();
      await pool.query("select 'switch-unmodified'");
      break;
  }
  client.release();
}

export async function switchBreakRestoresAlias(other: any) {
  const client = await pool.connect();
  var alias = client;
  switch (0) {
    case 0:
      const { alias } = other;
      alias.release();
      break;
  }
  alias.release();
  await pool.query("select 'switch-break-restored'");
  client.release();
}

export async function explicitBlockRestoresAlias(other: any) {
  const client = await pool.connect();
  var alias = client;
  {
    const { alias } = other;
    alias.release();
    await pool.query("select 'explicit-block-shadowed'");
  }
  alias.release();
  await pool.query("select 'explicit-block-restored'");
  client.release();
}
