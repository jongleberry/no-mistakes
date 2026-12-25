import { read } from "@example/db";

export function readMany(ids: string[]) {
  return read(ids);
}
