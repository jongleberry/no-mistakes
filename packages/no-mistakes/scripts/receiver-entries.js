const { copyFileSync, mkdirSync, mkdtempSync, rmSync } = require("node:fs");
const { tmpdir } = require("node:os");
const { join } = require("node:path");

const source = join(
  __dirname,
  "../../../test-cases/rules/query-reached-per-item/provenance-fixture",
);

// These entries import only the external Valkey target. Keep the original
// relative paths and effects configuration without scanning sibling scenarios.
async function withReceiverEntries(entries, run) {
  const root = mkdtempSync(join(tmpdir(), "nm-receivers-"));
  try {
    mkdirSync(join(root, "src/nested-receiver-containers"), { recursive: true });
    for (const file of [".no-mistakes.yml", ...entries]) {
      copyFileSync(join(source, file), join(root, file));
    }
    await run(root);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}

module.exports = { withReceiverEntries };
