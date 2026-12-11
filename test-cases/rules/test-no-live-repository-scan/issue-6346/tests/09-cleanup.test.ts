import { afterEach, test, vi } from "vitest";
import { mkdir, mkdtemp, readdir } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
let sessionId: string;
test("opens a session", async () => {
  const root = await mkdtemp(join(tmpdir(), "scan-"));
  vi.stubEnv("TMPDIR", root);
  sessionId = await createSession(root);
});
afterEach(async () => {
  await readdir(join(tmpdir(), "sessions", sessionId));
});

async function createSession(root: string) {
  const id = "current";
  await mkdir(join(root, "sessions", id), { recursive: true });
  return id;
}
