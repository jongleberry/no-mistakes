const { cp, mkdtemp, rename, rm } = require("node:fs/promises");
const { tmpdir } = require("node:os");
const { join } = require("node:path");

// Keep the over-limit source out of the repository's own analysis inventory.
function withSizeFixture(run) {
  return async () => {
    const root = await mkdtemp(join(tmpdir(), "nm-source-size-"));
    try {
      await cp(
        join(__dirname, "../../../../test-cases/codebase-analysis/source-policy/size"),
        root,
        {
          recursive: true,
        },
      );
      const file = join(root, "unlimited/bundle.ts");
      await rename(file + ".txt", file);
      await run(root);
    } finally {
      await rm(root, { recursive: true, force: true });
    }
  };
}

module.exports = { withSizeFixture };
