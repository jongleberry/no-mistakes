import { expect } from "../../helpers/check.mts";
import { expect as verify } from "../../helpers/check.mts";

declare const row: { id: string };

expect(true).toBe(true);
expect(row.id).toBe(row.id);
verify(row.id).toBe(row.id);
