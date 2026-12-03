const { spawnSync } = require("node:child_process");
const { createHash } = require("node:crypto");
const {
  closeSync,
  constants,
  copyFileSync,
  fstatSync,
  lstatSync,
  mkdirSync,
  openSync,
  readFileSync,
  realpathSync,
  renameSync,
  rmSync,
  utimesSync,
  writeFileSync,
} = require("node:fs");
const { dirname, join, relative, resolve } = require("node:path");

const harnessPath = /^debug\/(?:deps\/|build\/no-mistakes\/[a-f0-9]+\/out\/)no_mistakes-[a-f0-9]+$/;
const copy = (from, to) =>
  copyFileSync(from, to, constants.COPYFILE_EXCL | constants.COPYFILE_FICLONE);

function regularDirectory(directory) {
  const path = resolve(directory);
  if (realpathSync(path) !== path || !lstatSync(path).isDirectory())
    throw new Error("Coverage cache directory must be a regular directory");
  return path;
}

function readPairingFile(directory, name, limit) {
  const file = join(regularDirectory(directory), name);
  const fd = openSync(file, constants.O_RDONLY | constants.O_NOFOLLOW | constants.O_NONBLOCK);
  try {
    const info = fstatSync(fd);
    if (!info.isFile() || info.size > limit)
      throw new Error("Unsupported coverage cache metadata size or type");
    return readFileSync(fd);
  } finally {
    closeSync(fd);
  }
}

function inputHash(temp) {
  const directory = join(temp, "nm-coverage-cargo-inputs");
  const bytes = readPairingFile(directory, "cargo-cache-inputs.json", 16 * 1024 ** 2);
  return createHash("sha256").update(bytes).digest("hex");
}

function cacheKey(temp, workspaceKey) {
  if (!workspaceKey?.startsWith("coverage-workspace-v3-") || /[\r\n]/.test(workspaceKey))
    throw new Error("Unexpected coverage workspace key");
  return "coverage-lib-executable-v2-" + workspaceKey + "-" + inputHash(regularDirectory(temp));
}

function save(target, temp, archive) {
  const rootTemp = regularDirectory(temp);
  const inputs = inputHash(rootTemp);
  const cache = join(rootTemp, "nm-coverage-library-executable");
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
  const to = join(regularDirectory(cache), "executable");
  copy(from, to);
  utimesSync(to, info.atime, info.mtime);
  writeFileSync(join(cache, "identity.json"), JSON.stringify({ path, inputs }), { flag: "wx" });
}

function restore(target, temp) {
  const rootTemp = regularDirectory(temp);
  const cache = join(rootTemp, "nm-coverage-library-executable");
  const identity = readPairingFile(cache, "identity.json", 4096);
  let manifest;
  try {
    manifest = JSON.parse(identity);
  } catch {
    throw new Error("Invalid coverage library cache identity");
  }
  const { path, inputs } = manifest;
  if (typeof path !== "string" || !harnessPath.test(path) || path.includes("\n"))
    throw new Error("Unexpected cached coverage library executable path");
  if (typeof inputs !== "string" || !/^[a-f0-9]{64}$/.test(inputs))
    throw new Error("Invalid cached coverage compiler input hash");
  if (inputs !== inputHash(rootTemp)) {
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
    if (mode === "key" && args.length === 2) console.log(cacheKey(...args));
    else if (mode === "save" && args.length === 3) save(...args);
    else if (mode === "restore" && args.length === 2) restore(...args);
    else
      throw new Error(
        "Expected key <runner-temp> <workspace-key>, save <target> <runner-temp> <archive>, or restore <target> <runner-temp>",
      );
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}

module.exports = { cacheKey };
