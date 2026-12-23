import { readdirSync } from "node:fs";

export function envAfterUnknown(): string[] {
  readdirSync(unknownRoot);
  const captured = process.env.LATER_ROOT ?? "./tmp/later";
  return readdirSync(captured);
}
