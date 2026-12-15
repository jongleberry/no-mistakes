import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { it } from "vitest";
import { scanCjs } from "../../scanner/cjs.cts";
import { scanEsm } from "../../scanner/esm.mts";
import { runConsumer } from "../src/consumer.mts";

it("scans only an owned temporary directory", async () => {
  const root = mkdtempSync(join(tmpdir(), "dual-export-"));
  try {
    scanEsm(root);
    scanCjs(root);
    await runConsumer();
  } finally {
    rmSync(root, { recursive: true });
  }
});
