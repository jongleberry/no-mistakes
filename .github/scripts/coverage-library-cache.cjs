const { spawnSync } = require("node:child_process");
const { createHash } = require("node:crypto");
const {
  constants,
  copyFileSync,
  lstatSync,
  mkdirSync,
  readFileSync,
  realpathSync,
  renameSync,
  rmSync,
  utimesSync,
  writeFileSync,
} = require("node:fs");
const { dirname, join, relative } = require("node:path");

const harnessPath = /^debug\/(?:deps\/|build\/no-mistakes\/[a-f0-9]+\/out\/)no_mistakes-[a-f0-9]+$/;
const inputHash = (manifest) => createHash("sha256").update(readFileSync(manifest)).digest("hex");
const copy = (from, to) => copyFileSync(from, to, constants.COPYFILE_FICLONE);

function save(target, manifest, cache, archive) {
  const metadata = spawnSync(
    "tar",
    [
      "--zstd",
      "--extract",
      "--to-stdout",
      "--occurrence",
      "--file",
      archive,
      "target/nextest/binaries-metadata.json",
    ],
    { encoding: "utf8", maxBuffer: 1024 * 1024 },
  );
  if (metadata.error) throw metadata.error;
  if (metadata.status !== 0) throw new Error(metadata.stderr);
  const binary = JSON.parse(metadata.stdout)["rust-binaries"]["no-mistakes"];
  if (binary?.kind !== "lib") throw new Error("No coverage library test executable in archive");
  const root = realpathSync(target);
  const path = relative(root, realpathSync(binary["binary-path"]));
  if (!harnessPath.test(path)) throw new Error("Unexpected coverage library executable path");
  const from = join(root, path);
  const info = lstatSync(from);
  if (!info.isFile() || info.size > 1024 ** 3)
    throw new Error("Unsupported coverage library executable size or type");

  mkdirSync(cache, { recursive: true });
  const to = join(cache, "executable");
  copy(from, to);
  utimesSync(to, info.atime, info.mtime);
  writeFileSync(
    join(cache, "identity.json"),
    JSON.stringify({ path, inputs: inputHash(manifest) }),
  );
}

function restore(target, manifest, cache) {
  const { path, inputs } = JSON.parse(readFileSync(join(cache, "identity.json"), "utf8"));
  if (!harnessPath.test(path))
    throw new Error("Unexpected cached coverage library executable path");
  if (inputs !== inputHash(manifest)) {
    console.log("Coverage library executable cache has a different compiler input manifest");
    return;
  }
  const from = join(cache, "executable");
  const info = lstatSync(from);
  if (!info.isFile() || info.size > 1024 ** 3)
    throw new Error("Unsupported cached coverage executable size or type");
  const root = realpathSync(target);
  const to = join(root, path);
  const parent = realpathSync(dirname(to));
  if (parent !== dirname(to))
    throw new Error("Coverage executable output directory uses a symlink");
  const partial = to + ".coverage-cache-partial";
  try {
    copy(from, partial);
    utimesSync(partial, info.atime, info.mtime);
    renameSync(partial, to);
  } finally {
    rmSync(partial, { force: true });
  }
  console.log("Restored coverage library executable for Cargo fingerprint validation");
}

if (require.main === module) {
  try {
    const [mode, ...args] = process.argv.slice(2);
    if (mode === "save" && args.length === 4) save(...args);
    else if (mode === "restore" && args.length === 3) restore(...args);
    else
      throw new Error(
        "Expected save <target> <manifest> <cache> <archive> or restore <target> <manifest> <cache>",
      );
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
module.exports = { restore };
