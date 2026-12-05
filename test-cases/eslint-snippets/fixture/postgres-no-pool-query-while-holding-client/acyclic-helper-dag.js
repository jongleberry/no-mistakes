import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

function h0() { return pool.query("select 1"); }
function h1() { h0(); return h0(); }
function h2() { h1(); return h1(); }
function h3() { h2(); return h2(); }
function h4() { h3(); return h3(); }
function h5() { h4(); return h4(); }
function h6() { h5(); return h5(); }
function h7() { h6(); return h6(); }
function h8() { h7(); return h7(); }
function h9() { h8(); return h8(); }
function h10() { h9(); return h9(); }
function h11() { h10(); return h10(); }
function h12() { h11(); return h11(); }

export async function loadOrder() {
  const client = await pool.connect();
  try {
    return await h12();
  } finally {
    client.release();
  }
}
