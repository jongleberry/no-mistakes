const { execFileSync } = require("node:child_process");
const {
  extraOwnersForPath,
  isRustIndependentPath,
  selectRustCrates,
} = require("./rust-crate-scope.cjs");

const RUST_INPUT =
  /(\.rs$|(^|\/)Cargo\.(toml|lock)$|^rust-toolchain|(^|\/)\.?clippy\.toml$|^\.cargo\/)/;
const RUST_TREES = /^(crates|fixtures|test-cases)\//;

function clippyArgs(changes, options) {
  if (changes.length === 0) return [];
  const selection = selectRustCrates(changes, {
    ...options,
    triggersRust: (filePath) =>
      RUST_INPUT.test(filePath) ||
      extraOwnersForPath(filePath).length > 0 ||
      (RUST_TREES.test(filePath) && !isRustIndependentPath(filePath)),
  });
  if (selection.all) return ["--workspace"];
  return [...selection.selectedCrates].sort().map((name) => {
    if (!/^[\w-]+$/.test(name)) throw new Error(`Unsupported Cargo package name: ${name}`);
    return `--package=${name}`;
  });
}

if (require.main === module) {
  const [base, head] = process.argv.slice(2);
  try {
    const changedPaths = execFileSync(
      "git",
      ["diff", "-z", "--no-renames", "--name-only", base, head, "--"],
      { encoding: "utf8" },
    );
    const changes = changedPaths
      .split("\0")
      .filter(Boolean)
      .map((filePath) => ({ path: filePath }));
    if (changes.length > 0) {
      const repoRoot = execFileSync("git", ["rev-parse", "--show-toplevel"], {
        encoding: "utf8",
      }).replace(/\r?\n$/, "");
      process.stdout.write(clippyArgs(changes, { repoRoot }).join("\n"));
    }
  } catch (error) {
    console.error(`Could not determine Clippy scope: ${error.message}`);
    process.exitCode = 1;
  }
}

module.exports = { clippyArgs };
