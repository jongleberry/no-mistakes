import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(cond) {
  const client = await pool.connect();
  async function h0() {
    return client.query("select 1");
  }
  async function h1() {
    return cond ? h0() : h0();
  }
  async function h2() {
    return cond ? h1() : h1();
  }
  async function h3() {
    return cond ? h2() : h2();
  }
  async function h4() {
    return cond ? h3() : h3();
  }
  async function h5() {
    return cond ? h4() : h4();
  }
  async function h6() {
    return cond ? h5() : h5();
  }
  async function h7() {
    return cond ? h6() : h6();
  }
  async function h8() {
    return cond ? h7() : h7();
  }
  async function h9() {
    return cond ? h8() : h8();
  }
  async function h10() {
    return cond ? h9() : h9();
  }
  async function h11() {
    return cond ? h10() : h10();
  }
  async function h12() {
    return cond ? h11() : h11();
  }
  async function h13() {
    return cond ? h12() : h12();
  }
  async function h14() {
    return cond ? h13() : h13();
  }
  async function h15() {
    return cond ? h14() : h14();
  }
  async function h16() {
    return cond ? h15() : h15();
  }
  async function h17() {
    return cond ? h16() : h16();
  }
  async function h18() {
    return cond ? h17() : h17();
  }
  async function h19() {
    return cond ? h18() : h18();
  }
  async function h20() {
    return cond ? h19() : h19();
  }
  try {
    return await h20();
  } finally {
    client.release();
  }
}
