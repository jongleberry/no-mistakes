import { readdirSync } from "node:fs";

export function envBeforeUnknown(): string[] {
  performance.now();
  const captured = process.env.EARLIER_ROOT ?? "./tmp/earlier";
  readdirSync(captured);
  return readdirSync(unknownRoot);
}
