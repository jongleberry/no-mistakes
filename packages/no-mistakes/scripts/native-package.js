"use strict";

const { constants, existsSync, accessSync, statSync } = require("node:fs");
const { join } = require("node:path");

const MIN_GLIBC = [2, 35];

const PACKAGE_NAMES = new Map([
  ["darwin/arm64", "no-mistakes-darwin-arm64"],
  ["linux/arm64", "no-mistakes-linux-arm64-gnu"],
  ["linux/x64", "no-mistakes-linux-x64-gnu"],
  ["win32/x64", "no-mistakes-win32-x64-msvc"],
]);

function nativePackageName(platform = process.platform, arch = process.arch) {
  return PACKAGE_NAMES.get(`${platform}/${arch}`);
}

function unsupportedPlatformMessage(platform = process.platform, arch = process.arch) {
  return `Unsupported platform ${platform}/${arch}. Install with \`cargo install --locked no-mistakes\` instead.`;
}

function glibcVersion(report = process.report) {
  try {
    const header = report?.getReport?.().header;
    return header?.glibcVersionRuntime || header?.glibcVersionCompiler || undefined;
  } catch {
    return undefined;
  }
}

function supportedGlibc(report = process.report) {
  const version = glibcVersion(report);
  if (!version) return false;
  const [major, minor] = version.split(".").map((part) => Number.parseInt(part, 10));
  return (
    Number.isInteger(major) &&
    Number.isInteger(minor) &&
    (major > MIN_GLIBC[0] || (major === MIN_GLIBC[0] && minor >= MIN_GLIBC[1]))
  );
}

function unsupportedGlibcMessage(report = process.report) {
  const version = glibcVersion(report);
  const detected = version
    ? `Detected glibc ${version}.`
    : "Could not detect a supported glibc runtime.";
  return `Linux native packages require glibc 2.35 or newer. ${detected} On Alpine and other musl systems, switch to a glibc image such as \`node:24-bookworm\` for both the CLI and the Node API. To build only the CLI from source, install a Rust toolchain and run \`cargo install --locked no-mistakes\`.`;
}

function missingPackageMessage(name, { staged, unusableCli = false }) {
  if (staged) {
    return `The native package ${name} has ${unusableCli ? "an unusable CLI artifact" : "no staged artifacts"}. From the no-mistakes repository run \`pnpm run build:native\`.`;
  }
  return `The optional native package ${name} is ${unusableCli ? "not executable" : "unavailable"}. Run \`npm install no-mistakes\` or \`pnpm install\` to repair optional dependencies.`;
}

function localPackagePath(name) {
  const path = join(__dirname, "..", "..", name);
  return existsSync(join(path, "package.json")) ? path : undefined;
}

function usableCli(path, platform = process.platform) {
  try {
    if (!statSync(path).isFile()) return false;
    if (platform === "win32") return true;
    accessSync(path, constants.X_OK);
    return true;
  } catch {
    return false;
  }
}

function resolveNativePackage({
  platform = process.platform,
  arch = process.arch,
  resolve = require.resolve,
  resolveLocalPackage = localPackagePath,
  localArtifactExists = existsSync,
  isUsableCli = usableCli,
  report = process.report,
} = {}) {
  const name = nativePackageName(platform, arch);
  if (!name) throw new Error(unsupportedPlatformMessage(platform, arch));
  if (platform === "linux" && !supportedGlibc(report)) {
    throw new Error(unsupportedGlibcMessage(report));
  }
  let unusableCli = false;
  try {
    const addonPath = resolve(name);
    let cliPath;
    try {
      const candidate = resolve(`${name}/bin/no-mistakes${platform === "win32" ? ".exe" : ""}`);
      // Node can append .node to the extensionless CLI request in addon-only packages.
      if (candidate === addonPath) return { name, cliPath: undefined, addonPath };
      if (isUsableCli(candidate, platform)) cliPath = candidate;
      else unusableCli = true;
    } catch {
      // Single-binary npm platform packages ship only bin/no-mistakes.node.
    }
    if (!unusableCli) return { name, cliPath, addonPath };
  } catch {
    // The package may still be available as the repository's sibling staging package.
  }
  const local = resolveLocalPackage(name);
  if (local) {
    const addonPath = join(local, "bin", "no-mistakes.node");
    if (!localArtifactExists(addonPath)) {
      throw new Error(missingPackageMessage(name, { staged: true }));
    }
    const candidate = join(local, "bin", `no-mistakes${platform === "win32" ? ".exe" : ""}`);
    let cliPath;
    if (localArtifactExists(candidate)) {
      if (!isUsableCli(candidate, platform)) {
        throw new Error(missingPackageMessage(name, { staged: true, unusableCli: true }));
      }
      cliPath = candidate;
    }
    return { name, cliPath, addonPath };
  }
  let installed = false;
  try {
    resolve(`${name}/package.json`);
    installed = true;
  } catch {}
  throw new Error(
    missingPackageMessage(name, { staged: false, unusableCli: installed && unusableCli }),
  );
}

module.exports = {
  glibcVersion,
  nativePackageName,
  localPackagePath,
  resolveNativePackage,
  supportedGlibc,
  unsupportedGlibcMessage,
  unsupportedPlatformMessage,
  usableCli,
};
