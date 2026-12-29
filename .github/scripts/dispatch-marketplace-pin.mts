import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { distTag } from "./publish-npm.mts";

const DEFAULT_TARGET_REPO = "jongleberry/ratchet-stack";
const EVENT_TYPE = "no-mistakes-plugin-release";
const PLUGIN_NAME = "no-mistakes";
const SOURCE_REPO = "jongleberry/no-mistakes";
const PLUGIN_MANIFESTS = [
  "plugins/no-mistakes/.claude-plugin/plugin.json",
  "plugins/no-mistakes/.codex-plugin/plugin.json",
];
const STRICT_SEMVER =
  /^(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?$/;
const FULL_SHA = /^[0-9a-f]{40}$/;
const REPO_SLUG = /^[\w.-]+\/[\w.-]+$/;

function verifyPluginManifests(repoRoot, version) {
  for (const relPath of PLUGIN_MANIFESTS) {
    const file = join(repoRoot, relPath);
    const manifest = JSON.parse(readFileSync(file, "utf8"));
    if (manifest.name !== PLUGIN_NAME) {
      throw new Error(`${relPath} names plugin "${manifest.name}", expected "${PLUGIN_NAME}"`);
    }
    if (manifest.version !== version) {
      throw new Error(`${relPath} has version "${manifest.version}", expected "${version}"`);
    }
  }
}

function planMarketplaceDispatch({
  version,
  releaseSha,
  latestVersion,
  repoRoot,
  targetRepo = DEFAULT_TARGET_REPO,
}) {
  if (!STRICT_SEMVER.test(version || "")) {
    throw new Error(`Expected a strict SemVer version, received ${JSON.stringify(version)}`);
  }
  if (!FULL_SHA.test(releaseSha || "")) {
    throw new Error(`Expected a 40-character commit SHA, received ${JSON.stringify(releaseSha)}`);
  }
  if (!REPO_SLUG.test(targetRepo || "")) {
    throw new Error(`Expected owner/repo target repository, received ${JSON.stringify(targetRepo)}`);
  }
  verifyPluginManifests(repoRoot, version);
  if (distTag(version, latestVersion) === "backfill") {
    return {
      action: "skip",
      reason: `v${version} is not a newer stable release than npm latest (${latestVersion})`,
      version,
      latestVersion,
    };
  }
  return {
    action: "dispatch",
    targetRepo,
    payload: {
      event_type: EVENT_TYPE,
      client_payload: {
        plugin: PLUGIN_NAME,
        repository: SOURCE_REPO,
        version,
        tag: `v${version}`,
        sha: releaseSha,
      },
    },
  };
}

function readNpmLatest(run = spawnSync) {
  const result = run("npm", ["view", PLUGIN_NAME, "dist-tags.latest", "--json", "--prefer-online"], {
    encoding: "utf8",
    timeout: 30000,
  });
  if (result.error) throw result.error;
  if (result.status !== 0) {
    throw new Error(`npm view ${PLUGIN_NAME} dist-tags.latest failed: ${result.stderr}`);
  }
  const raw = (result.stdout || "").trim();
  if (!raw) return null;
  const parsed = JSON.parse(raw);
  return typeof parsed === "string" ? parsed : null;
}

async function sendRepositoryDispatch({
  targetRepo,
  payload,
  token,
  apiBase = "https://api.github.com",
  fetchImpl = fetch,
  sleep = delay,
}) {
  if (!token) {
    throw new Error("Missing marketplace dispatch token (MARKETPLACE_DISPATCH_TOKEN)");
  }
  const url = `${apiBase}/repos/${targetRepo}/dispatches`;
  const maxAttempts = 3;
  for (let attempt = 1; attempt <= maxAttempts; attempt++) {
    let response;
    try {
      response = await fetchImpl(url, {
        method: "POST",
        headers: {
          Accept: "application/vnd.github+json",
          Authorization: `Bearer ${token}`,
          "X-GitHub-Api-Version": "2022-11-28",
          "Content-Type": "application/json",
        },
        body: JSON.stringify(payload),
      });
    } catch (error) {
      if (attempt === maxAttempts) {
        throw new Error(`Failed to dispatch ${payload.event_type} to ${targetRepo}: ${error.message}`);
      }
      await sleep(attempt * 1000);
      continue;
    }
    if (response.ok) return { status: response.status };
    const body = await response.text();
    const retryable = response.status === 429 || response.status >= 500;
    if (!retryable) {
      throw new Error(
        `GitHub rejected ${payload.event_type} dispatch to ${targetRepo} with HTTP ${response.status}: ${body}. Verify RELEASE_APP_ID is installed on ${targetRepo} with Contents: write permission.`,
      );
    }
    if (attempt === maxAttempts) {
      throw new Error(
        `GitHub returned HTTP ${response.status} dispatching ${payload.event_type} to ${targetRepo} after ${maxAttempts} attempts: ${body}`,
      );
    }
    await sleep(attempt * 1000);
  }
}

function parseArgs(argv, env = process.env) {
  const options = {
    version: env.RELEASE_VERSION,
    releaseSha: env.RELEASE_SHA,
    repoRoot: process.cwd(),
    targetRepo: env.MARKETPLACE_REPO || DEFAULT_TARGET_REPO,
    latestVersion: undefined,
    dryRun: false,
    token: env.MARKETPLACE_DISPATCH_TOKEN,
  };
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === "--dry-run") {
      options.dryRun = true;
    } else if (arg === "--version") {
      options.version = argv[++i];
    } else if (arg === "--sha") {
      options.releaseSha = argv[++i];
    } else if (arg === "--repo-root") {
      options.repoRoot = argv[++i];
    } else if (arg === "--target-repo") {
      options.targetRepo = argv[++i];
    } else if (arg === "--latest") {
      options.latestVersion = argv[++i];
    } else {
      throw new Error(`Unknown argument: ${arg}`);
    }
  }
  return options;
}

async function main(
  argv = process.argv.slice(2),
  env = process.env,
  { readLatest = readNpmLatest, sendDispatch = sendRepositoryDispatch, log = console.log } = {},
) {
  const options = parseArgs(argv, env);
  const latestVersion =
    options.latestVersion === undefined ? readLatest() : options.latestVersion;
  const plan = planMarketplaceDispatch({
    version: options.version,
    releaseSha: options.releaseSha,
    latestVersion,
    repoRoot: options.repoRoot,
    targetRepo: options.targetRepo,
  });
  if (plan.action === "skip") {
    log(`Skipping marketplace pin: ${plan.reason}`);
    return plan;
  }
  if (options.dryRun) {
    log(JSON.stringify(plan, null, 2));
    return plan;
  }
  await sendDispatch({
    targetRepo: plan.targetRepo,
    payload: plan.payload,
    token: options.token,
  });
  log(
    `Dispatched ${EVENT_TYPE} to ${plan.targetRepo} for v${options.version} (${options.releaseSha})`,
  );
  return plan;
}

export {
  DEFAULT_TARGET_REPO,
  EVENT_TYPE,
  PLUGIN_MANIFESTS,
  PLUGIN_NAME,
  SOURCE_REPO,
  main,
  parseArgs,
  planMarketplaceDispatch,
  readNpmLatest,
  sendRepositoryDispatch,
  verifyPluginManifests,
};

if (import.meta.main) {
  main().catch((error) => {
    console.error(error.message);
    process.exitCode = 1;
  });
}
