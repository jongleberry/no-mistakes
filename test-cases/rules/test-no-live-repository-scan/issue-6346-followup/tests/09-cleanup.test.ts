import { mkdirSync, mkdtempSync, readdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, test, vi } from "vitest";

let ticketId: string;
test("opens a ticket workspace", () => {
  const scratch = mkdtempSync(join(tmpdir(), "tickets-"));
  vi.stubEnv("TMPDIR", scratch);
  vi.stubEnv("TEMP", scratch);
  ticketId = openTicket(scratch);
});
afterEach(() => {
  readdirSync(join(tmpdir(), "tickets", ticketId));
});

function openTicket(scratch: string) {
  const ticket = "sample";
  mkdirSync(join(scratch, "tickets", ticket), { recursive: true });
  return ticket;
}
