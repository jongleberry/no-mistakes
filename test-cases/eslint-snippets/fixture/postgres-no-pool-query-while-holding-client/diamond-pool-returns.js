import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

function f0() {
  return pool;
}
function f1(b) {
  return b ? f0(b) : f0(!b);
}
function f2(b) {
  return b ? f1(b) : f1(!b);
}
function f3(b) {
  return b ? f2(b) : f2(!b);
}
function f4(b) {
  return b ? f3(b) : f3(!b);
}
function f5(b) {
  return b ? f4(b) : f4(!b);
}
function f6(b) {
  return b ? f5(b) : f5(!b);
}
function f7(b) {
  return b ? f6(b) : f6(!b);
}
function f8(b) {
  return b ? f7(b) : f7(!b);
}
function f9(b) {
  return b ? f8(b) : f8(!b);
}
function f10(b) {
  return b ? f9(b) : f9(!b);
}
function f11(b) {
  return b ? f10(b) : f10(!b);
}
function f12(b) {
  return b ? f11(b) : f11(!b);
}
function f13(b) {
  return b ? f12(b) : f12(!b);
}
function f14(b) {
  return b ? f13(b) : f13(!b);
}
function f15(b) {
  return b ? f14(b) : f14(!b);
}
function f16(b) {
  return b ? f15(b) : f15(!b);
}
function f17(b) {
  return b ? f16(b) : f16(!b);
}
function f18(b) {
  return b ? f17(b) : f17(!b);
}
function f19(b) {
  return b ? f18(b) : f18(!b);
}
function f20(b) {
  return b ? f19(b) : f19(!b);
}

export async function loadOrder(flag) {
  const client = await pool.connect();
  client.release();
  return await f20(flag).query("select 1");
}
