import "acorn-walk";
import { parse } from "acorn-loose";
import { d } from "@pgsql/deparser";
type Env = { LIMITER_SEARCH?: string };
interface Other {
  LIMITER_OTHER?: string;
}
export const o = { LIMITER_VALUE: 1 };
export async function load(p: string) {
  await import(p);
  require(`./${p}`);
  await import("left-pad");
}
