import { mkdtempSync, readdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, beforeEach, test, vi } from "vitest";

let ticketPath: string;
beforeEach(() => {
  const scratch = mkdtempSync(join(tmpdir(), "tickets-"));
  vi.stubEnv("TMPDIR", scratch);
  vi.stubEnv("TEMP", scratch);
  ticketPath = mkdtempSync(join(scratch, "ticket-"));
});
test("opens a ticket workspace", () => ticketPath);
afterEach(() => readdirSync(ticketPath));
