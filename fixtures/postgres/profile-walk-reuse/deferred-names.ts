import { send as run } from "./missing";

async function report(flag: boolean, id: number) {
  let sql = "SELECT 1";
  if (flag) sql = "SELECT 2";
  await run<number>(sql, [id]);
  await run({ text: flag ? "SELECT 4" : "SELECT 5" });
  try {
    if (flag) await run?.("SELECT $1", [id]);
  } catch {}
}

function shadow() {
  const run = (value: string) => value;
  run("SELECT 3");
}
