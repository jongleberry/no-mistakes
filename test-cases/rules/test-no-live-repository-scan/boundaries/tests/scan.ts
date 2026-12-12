import { readdirSync } from "node:fs";

export function scan() {
  readdirSync(process.env.LONG_ROOT ?? "");
  readdirSync(process.env.SHORT_ROOT ?? "");
}
