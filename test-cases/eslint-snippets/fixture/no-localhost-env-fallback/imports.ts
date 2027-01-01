import process from "node:process";
import * as runtime from "process";
import { env } from "node:process";
import { env as settings } from "process";

const a = process.env.PUBLIC_URL ?? "localhost";
const b = runtime.env.PUBLIC_URL ?? "localhost";
const c = env.PUBLIC_URL ?? "localhost";
const d = settings.PUBLIC_URL ?? "localhost";

function local(process) {
  return process.env.PUBLIC_URL ?? "localhost";
}
