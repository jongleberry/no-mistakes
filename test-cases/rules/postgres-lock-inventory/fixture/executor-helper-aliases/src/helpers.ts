import { query } from "@example/db";

export const read = (exec) => exec(String.raw`SELECT id FROM accounts`);
export const lock = async function (exec) {
  return exec(String.raw`SELECT id FROM accounts FOR UPDATE`);
};
export const readWithOptions = ({ client }) =>
  query("SELECT id FROM accounts", [], { query: client });
export const lockWithOptions = ({ client }) =>
  query("SELECT id FROM accounts FOR UPDATE", [], { query: client });
