import { read } from "@example/db";

export const User = { load: (id: string) => read(id) };
export type User = typeof User;

export function run(id: string) {
  return read(id);
}
export interface run {
  label: string;
}
