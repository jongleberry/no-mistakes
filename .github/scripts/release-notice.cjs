const { copyFileSync } = require("node:fs");
const { join } = require("node:path");

function stageReleaseNotice(directory) {
  if (!directory) {
    throw new Error("Usage: node release-notice.cjs <release asset directory>");
  }
  copyFileSync(
    join(__dirname, "../../crates/no-mistakes-tree-sitter-dockerfile/LICENSE"),
    join(directory, "LICENSE-tree-sitter-dockerfile"),
  );
}

if (require.main === module) {
  stageReleaseNotice(process.argv[2]);
}

module.exports = { stageReleaseNotice };
