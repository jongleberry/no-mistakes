import { query as run } from "@example/db";
import { text } from "./missing";

export function check(input: string, choose: boolean) {
  run(input); run(text);
  let sql = "select 1";
  sql = input;
  run(sql);
  run(choose ? "select 1" : input);
  run?.(input);
  // no-mistakes-disable-next-line postgres-lock-reason: checked outside this function
  run(input);
  run("select 1 offset 2");
  run("select 1");
  function local(run: (statement: string) => void) {
    run(input);
  }
  run("select from ;");
  return local;
}
