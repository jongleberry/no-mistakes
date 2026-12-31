import { read } from "@example/db";
import sql from "sql-template-strings";

function touch(value) {
  value.append(sql` FOR UPDATE`);
  return true;
}

function pick(value) {
  return value;
}

function viaCall() {
  const statement = sql`SELECT * FROM bins`;
  const alias = pick(statement);
  if (touch(alias)) statement.append(sql` SKIP LOCKED`);
  return statement;
}

function viaChoice(flag: boolean) {
  const statement = sql`SELECT * FROM bins`;
  const spare = sql`SELECT * FROM stock`;
  const alias = flag ? statement : spare;
  if (touch(alias)) statement.append(sql` /* touched */`);
  return statement;
}

function viaClosure(key: string) {
  const statement = sql`SELECT * FROM bins`;
  function acquire(code: string) {
    statement.append(sql` WHERE code = ${code} FOR UPDATE`);
    return true;
  }
  if (acquire(key)) statement.append(sql` NOWAIT`);
  return statement;
}

export function inspect(key: string, flag: boolean) {
  read(viaCall());
  read(viaChoice(flag));
  read(viaClosure(key));
}
