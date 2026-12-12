import { mkdirSync, mkdtempSync, readdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, test, vi } from "vitest";

let sessionId: string;
test("opens a session", () => {
  const scratch = mkdtempSync(join(tmpdir(), "sessions-"));
  vi.stubEnv("TMPDIR", scratch);
  vi.stubEnv("TEMP", scratch);
  sessionId = "sample";
  mkdirSync(join(scratch, "sessions", sessionId), { recursive: true });
});

afterEach(() => {
  const scratch = tmpdir();
  readdirSync(join(scratch, "sessions", sessionId));
});
