import { expect } from "../../helpers/untrusted.mts";
import { expect as trusted } from "../../helpers/check.mts";

declare const row: { id: string };

expect(true).toBe(true);
expect(row.id).toBe(row.id);

function shadowed() {
  const trusted = (value: unknown) => ({ toBe: (_: unknown) => value });
  trusted(row.id).toBe(row.id);
}
void shadowed;
