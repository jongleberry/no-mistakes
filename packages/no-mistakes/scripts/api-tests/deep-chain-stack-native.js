const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const { mkdtemp, rm, writeFile } = require("node:fs/promises");
const { tmpdir } = require("node:os");
const { join, resolve } = require("node:path");
const test = globalThis.test || require("node:test").test;

const addonPath = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;
const compiledAddonPath = addonPath && addonPath.endsWith(".node") ? addonPath : undefined;
const indexPath = resolve(__dirname, "../../index.js");
const OPERANDS = 20_000;
const MEMBER_SEGMENTS = 5_000;
const PURE_SQL_OPERANDS = 3_000;

function operatorChain(op, withRequire) {
  const parts = Array(OPERANDS).fill("a");
  if (withRequire) parts.push('require("./dep")');
  return `const a = 1;\nexport const v = ${parts.join(` ${op} `)};\n`;
}

function buildOperatorCases() {
  return [
    { file: "and-plain.ts", requiresDep: false, content: operatorChain("&&", false) },
    { file: "and-require.ts", requiresDep: true, content: operatorChain("&&", true) },
    { file: "or-plain.ts", requiresDep: false, content: operatorChain("||", false) },
    { file: "or-require.ts", requiresDep: true, content: operatorChain("||", true) },
    { file: "nullish-plain.ts", requiresDep: false, content: operatorChain("??", false) },
    { file: "nullish-require.ts", requiresDep: true, content: operatorChain("??", true) },
    { file: "add-plain.ts", requiresDep: false, content: operatorChain("+", false) },
    { file: "add-require.ts", requiresDep: true, content: operatorChain("+", true) },
  ];
}

async function writeRepo(dir, cases) {
  await writeFile(join(dir, "dep.ts"), "export const dep = 1;\n");
  await writeFile(
    join(dir, "package.json"),
    JSON.stringify({ name: "deep-chains-napi-test", private: true }),
  );
  await writeFile(
    join(dir, "tsconfig.json"),
    JSON.stringify({
      compilerOptions: { target: "ES2022", module: "CommonJS", moduleResolution: "node" },
    }),
  );
  await Promise.all(cases.map((entry) => writeFile(join(dir, entry.file), entry.content)));
}

function runNode(script, env) {
  const childEnv = { ...process.env, ...env };
  delete childEnv.RUST_MIN_STACK;
  const result = spawnSync(process.execPath, ["-e", script], {
    env: childEnv,
    encoding: "utf8",
    timeout: 60_000,
  });
  assert.ifError(result.error);
  assert.equal(result.signal, null, result.stderr);
  assert.equal(result.status, 0, `${result.stdout}\n${result.stderr}`);
  return result.stdout;
}

test(
  "compiled N-API handles 20,000-operand and 5,000-segment member chains without RUST_MIN_STACK",
  { skip: !compiledAddonPath, timeout: 60_000 },
  async () => {
    const repo = await mkdtemp(join(tmpdir(), "nm-deep-chains-"));
    const memberRepo = await mkdtemp(join(tmpdir(), "nm-deep-member-"));
    const lockDir = await mkdtemp(join(tmpdir(), "nm-deep-chains-lock-"));
    try {
      const cases = buildOperatorCases();
      await writeRepo(repo, cases);
      await writeRepo(memberRepo, [
        {
          file: "member-chain.ts",
          requiresDep: false,
          content: `declare const a: any;\nexport const v = a${".p".repeat(MEMBER_SEGMENTS)};\n`,
        },
      ]);

      const env = {
        NO_MISTAKES_TEST_NAPI_ADDON_PATH: compiledAddonPath,
        NO_MISTAKES_LOCK_DIR: lockDir,
        RAYON_NUM_THREADS: "4",
      };

      const depsOutput = runNode(
        `
          const api = require(${JSON.stringify(indexPath)});
          const repo = ${JSON.stringify(repo)};
          const memberRepo = ${JSON.stringify(memberRepo)};
          const cases = ${JSON.stringify(cases.map(({ file, requiresDep }) => ({ file, requiresDep })))};
          (async () => {
            for (const entry of cases) {
              const result = await api.dependencies({ root: repo, files: [entry.file], timeout: 0, lockTimeout: 0 });
              const paths = result.files.map((item) => item.path);
              const expected = entry.requiresDep ? ["dep.ts"] : [];
              if (JSON.stringify(paths) !== JSON.stringify(expected)) {
                throw new Error(entry.file + ": got " + JSON.stringify(paths));
              }
            }
            const all = await api.dependencies({
              root: repo,
              files: cases.map((entry) => entry.file),
              timeout: 0,
              lockTimeout: 0,
            });
            const allPaths = all.files.map((item) => item.path);
            if (JSON.stringify(allPaths) !== JSON.stringify(["dep.ts"])) {
              throw new Error("all: got " + JSON.stringify(allPaths));
            }
            const member = await api.dependencies({
              root: memberRepo,
              files: ["member-chain.ts"],
              timeout: 0,
              lockTimeout: 0,
            });
            if (member.files.length !== 0) {
              throw new Error("member-chain.ts: got " + JSON.stringify(member.files));
            }
            console.log("DEPS_OK");
          })().catch((error) => { console.error(error); process.exitCode = 1; });
        `,
        env,
      );
      assert.match(depsOutput, /DEPS_OK/u);

      // Run PureJsonTask in its own fresh process before any global Rayon pool exists.
      const pureOutput = runNode(
        `
          const api = require(${JSON.stringify(indexPath)});
          const source = "const a = 1;\\nexport const v = " + Array(${PURE_SQL_OPERANDS}).fill("a").join(" && ") + ";\\n";
          api.extractExecutedPostgresSql({
            sources: [
              { fileName: "chain.ts", source },
              { fileName: "other.ts", source: "export const other = 1;\\n" },
            ],
            importSpecifier: "pg",
          })
            .then(() => console.log("PURE_OK"))
            .catch((error) => { console.error(error); process.exitCode = 1; });
        `,
        env,
      );
      assert.match(pureOutput, /PURE_OK/u);

      const cliOutput = runNode(
        `
          const native = require(${JSON.stringify(compiledAddonPath)});
          native.runCli([
            "no-mistakes", "dependencies", "and-require.ts",
            "--root", ${JSON.stringify(repo)},
            "--timeout", "0", "--lock-timeout", "0", "--format", "json",
          ], false)
            .then((code) => {
              if (code !== 0) process.exitCode = code;
              else console.log("RUN_CLI_OK");
            })
            .catch((error) => { console.error(error); process.exitCode = 1; });
        `,
        env,
      );
      assert.match(cliOutput, /RUN_CLI_OK/u);
    } finally {
      await rm(repo, { recursive: true, force: true });
      await rm(memberRepo, { recursive: true, force: true });
      await rm(lockDir, { recursive: true, force: true });
    }
  },
);
