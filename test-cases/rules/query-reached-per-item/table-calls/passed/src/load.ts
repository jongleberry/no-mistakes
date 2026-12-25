import { read } from "@example/db";

export async function load(id: string) {
  return read(id);
}

export async function trim(id: string) {
  return id.trim();
}
