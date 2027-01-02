import { run as execute } from "@sample/db";
import { pending } from "./missing";

execute("SELECT 1\n");
export function useLocal(execute: Function, flag: boolean) {
  let chosen = flag ? execute : pending;
  chosen?.("SELECT 2");
  chosen = pending;
  return chosen("SELECT 3");
}
