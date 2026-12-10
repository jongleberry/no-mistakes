import { readdir } from "node:fs/promises";
export function list() {
  return readdir(process.env.RECORDS_ROOT!);
}
