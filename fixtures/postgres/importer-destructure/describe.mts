import { TARGETS } from "./targets.mts";

declare function describe(table: string): void;

export function describeTarget(name: string) {
  const row = TARGETS.find((t) => t.name === name);
  if (!row) return;
  const { table } = row;
  describe(table);
}
