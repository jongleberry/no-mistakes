import { Pool } from "pg";

const a = new Pool({ host: "a.example.invalid" });
const b = new Pool({ host: "b.example.invalid" });

function probe() {
  return a.query("select 1");
}

export function run() {
  b.connect(probe);
  a.connect(probe);
}
