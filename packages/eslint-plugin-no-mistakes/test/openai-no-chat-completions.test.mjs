// no-mistakes-disable-file test-correspondence: ESLint rule implementation lives in src/rules/openai-no-chat-completions.js
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import {
  oxlintFindings,
  pluginFindings,
  snapshotCases,
  snapshotDocument,
} from "./diagnostic-snapshot.mjs";
import { fixture, lint, plugin, require, __dirname } from "./helpers.mjs";

const { indexWrites, writesMatchingPrefix } = require("../src/rules/openai-chat-write-mutation.js");

const id = "openai-no-chat-completions";
const modules = { modules: ["openai"] };
const root = resolve(__dirname, "../../../test-cases/eslint-snippets/fixture", id);
const violation = "chatCompletions";
const unknown = "unanalyzable";

function check(name, options = modules) {
  return lint(
    fixture(`${id}/${name}`),
    { [`no-mistakes/${id}`]: ["error", options] },
    resolve(root, name),
  );
}

function hits(name, options = modules) {
  return check(name, options).map((message) => `${message.line}:${message.messageId}`);
}

const cases = [
  ["alias-member.mjs", [`5:${violation}`, `7:${violation}`, `8:${violation}`]],
  ["ambient.ts", [`3:${unknown}`]],
  ["awaited-assignment.mjs", [`5:${violation}`]],
  [
    "array-binding.mjs",
    [
      `5:${violation}`,
      `18:${unknown}`,
      `27:${violation}`,
      `33:${violation}`,
      `55:${unknown}`,
      `61:${unknown}`,
      `64:${unknown}`,
      `67:${unknown}`,
      `70:${violation}`,
      `73:${unknown}`,
      `77:${unknown}`,
      `81:${unknown}`,
      `85:${unknown}`,
      `91:${unknown}`,
      `94:${unknown}`,
      `98:${unknown}`,
      `113:${unknown}`,
      `126:${unknown}`,
      `131:${violation}`,
      `135:${unknown}`,
      `142:${violation}`,
      `149:${violation}`,
      `152:${unknown}`,
      `159:${unknown}`,
      `165:${violation}`,
    ],
  ],
  ["bind-call.mjs", [`5:${violation}`, `9:${unknown}`]],
  [
    "branching-trace.mjs",
    [
      `7:${violation}`,
      `15:${unknown}`,
      `16:${unknown}`,
      `17:${violation}`,
      `23:${violation}`,
      `24:${unknown}`,
      `27:${violation}`,
      `29:${unknown}`,
      `31:${violation}`,
      `41:${unknown}`,
      `43:${violation}`,
    ],
  ],
  ["call-result.mjs", [`4:${unknown}`, `5:${violation}`]],
  ["member-factory-result.mjs", [`8:${unknown}`, `9:${unknown}`]],
  ["catch-pattern.mjs", [`4:${unknown}`]],
  [
    "class-static.mjs",
    [
      `9:${unknown}`,
      `12:${unknown}`,
      `19:${unknown}`,
      `26:${unknown}`,
      `31:${unknown}`,
      `37:${unknown}`,
      `42:${unknown}`,
      `46:${unknown}`,
      `52:${unknown}`,
      `60:${unknown}`,
      `66:${unknown}`,
      `69:${unknown}`,
      `75:${unknown}`,
      `80:${unknown}`,
      `85:${unknown}`,
      `88:${unknown}`,
      `99:${unknown}`,
      `105:${unknown}`,
      `112:${unknown}`,
      `119:${unknown}`,
      `125:${unknown}`,
      `129:${unknown}`,
      `134:${unknown}`,
      `138:${unknown}`,
      `144:${unknown}`,
      `150:${unknown}`,
      `158:${unknown}`,
      `163:${unknown}`,
      `170:${unknown}`,
      `171:${unknown}`,
      `179:${unknown}`,
      `187:${unknown}`,
      `194:${unknown}`,
      `201:${unknown}`,
      `206:${unknown}`,
    ],
  ],
  [
    "client.mjs",
    [`4:${violation}`, `5:${violation}`, `8:${violation}`, `11:${violation}`, `13:${violation}`],
  ],
  [
    "conditional.mjs",
    [
      `6:${unknown}`,
      `8:${violation}`,
      `10:${violation}`,
      `12:${violation}`,
      `16:${violation}`,
      `17:${violation}`,
      `19:${unknown}`,
    ],
  ],
  [
    "constructor-alias.mjs",
    [
      `8:${unknown}`,
      `12:${unknown}`,
      `18:${unknown}`,
      `24:${unknown}`,
      `28:${violation}`,
      `35:${unknown}`,
      `41:${violation}`,
      `43:${violation}`,
    ],
  ],
  [
    "constructor-return.mjs",
    [
      `8:${unknown}`,
      `22:${violation}`,
      `30:${unknown}`,
      `38:${unknown}`,
      `45:${unknown}`,
      `52:${unknown}`,
      `64:${unknown}`,
      `72:${unknown}`,
      `81:${unknown}`,
      `89:${unknown}`,
      `97:${unknown}`,
      `98:${unknown}`,
      `103:${unknown}`,
      `111:${unknown}`,
      `112:${unknown}`,
    ],
  ],
  ["custom-module.mjs", []],
  [
    "depth-cap.mjs",
    [
      `14:${unknown}`,
      `26:${unknown}`,
      `50:${unknown}`,
      `61:${unknown}`,
      `73:${unknown}`,
      `76:${unknown}`,
      `89:${unknown}`,
      `93:${violation}`,
      `94:${unknown}`,
      `98:${unknown}`,
      `99:${violation}`,
      `106:${violation}`,
      `107:${unknown}`,
      `113:${unknown}`,
      `114:${violation}`,
      `126:${violation}`,
      `127:${unknown}`,
      `133:${unknown}`,
      `137:${unknown}`,
    ],
  ],
  [
    "destructure.mjs",
    [
      `4:${violation}`,
      `5:${violation}`,
      `7:${violation}`,
      `9:${violation}`,
      `10:${unknown}`,
      `11:${violation}`,
      `15:${violation}`,
      `30:${unknown}`,
      `45:${violation}`,
      `52:${violation}`,
      `68:${violation}`,
      `75:${violation}`,
      `89:${violation}`,
      `113:${violation}`,
      `127:${unknown}`,
      `136:${unknown}`,
      `144:${unknown}`,
      `167:${unknown}`,
      `174:${unknown}`,
      `186:${unknown}`,
      `194:${unknown}`,
      `201:${unknown}`,
      `208:${unknown}`,
      `215:${unknown}`,
      `228:${unknown}`,
      `236:${unknown}`,
      `263:${violation}`,
      `271:${unknown}`,
      `283:${unknown}`,
      `290:${unknown}`,
      `297:${violation}`,
      `304:${unknown}`,
      `323:${unknown}`,
      `336:${unknown}`,
      `340:${unknown}`,
      `344:${unknown}`,
      `355:${unknown}`,
    ],
  ],
  ["dynamic-import.mjs", [`3:${violation}`, `6:${unknown}`]],
  [
    "dynamic.mjs",
    [`6:${unknown}`, `7:${unknown}`, `10:${unknown}`, `13:${unknown}`, `15:${unknown}`],
  ],
  ["export-member.mjs", [`4:${violation}`]],
  [
    "edges.mjs",
    [
      `5:${unknown}`,
      `7:${unknown}`,
      `9:${violation}`,
      `11:${unknown}`,
      `14:${violation}`,
      `15:${unknown}`,
      `24:${unknown}`,
      `26:${unknown}`,
      `29:${violation}`,
      `31:${violation}`,
      `33:${unknown}`,
      `37:${unknown}`,
      `40:${unknown}`,
      `41:${unknown}`,
    ],
  ],
  ["extends.mjs", [`4:${violation}`, `5:${violation}`, `10:${unknown}`]],
  ["factory-object.mjs", []],
  [
    "factory.mjs",
    [
      `8:${violation}`,
      `9:${violation}`,
      `11:${violation}`,
      `21:${unknown}`,
      `22:${unknown}`,
      `24:${unknown}`,
      `30:${unknown}`,
      `35:${unknown}`,
      `37:${unknown}`,
      `44:${unknown}`,
      `47:${unknown}`,
      `55:${unknown}`,
      `58:${violation}`,
      `61:${unknown}`,
      `62:${unknown}`,
      `64:${unknown}`,
    ],
  ],
  ["file-specifier.mjs", []],
  [
    "for-of.mjs",
    [
      `5:${unknown}`,
      `16:${violation}`,
      `26:${unknown}`,
      `31:${violation}`,
      `38:${unknown}`,
      `45:${unknown}`,
      `52:${unknown}`,
      `59:${unknown}`,
      `66:${unknown}`,
      `73:${unknown}`,
      `78:${unknown}`,
      `85:${unknown}`,
      `90:${unknown}`,
      `95:${unknown}`,
      `104:${violation}`,
      `118:${unknown}`,
      `126:${unknown}`,
      `130:${unknown}`,
      `137:${violation}`,
      `149:${unknown}`,
      `165:${violation}`,
      `171:${unknown}`,
      `177:${violation}`,
      `183:${unknown}`,
      `190:${unknown}`,
      `198:${unknown}`,
      `206:${violation}`,
      `212:${unknown}`,
      `218:${unknown}`,
      `223:${unknown}`,
    ],
  ],
  ["import-equals.ts", [`4:${violation}`, `5:${violation}`, `6:${violation}`]],
  ["local-module.mjs", []],
  ["local-object.mjs", [`6:${unknown}`]],
  ["imported-iterables.mjs", [`11:${unknown}`, `17:${unknown}`]],
  [
    "object-numeric-keys.mjs",
    [
      `8:${violation}`,
      `10:${violation}`,
      `13:${unknown}`,
      `15:${violation}`,
      `16:${violation}`,
      `21:${violation}`,
      `27:${violation}`,
    ],
  ],
  ["logical-assign.mjs", [`4:${unknown}`, `5:${unknown}`, `6:${unknown}`, `9:${violation}`]],
  ["long.mjs", [`4:${violation}`]],
  ["mixed-factory.mjs", [`8:${unknown}`, `15:${violation}`, `22:${unknown}`]],
  ["named.mjs", [`3:${violation}`]],
  ["namespace.mjs", [`4:${violation}`, `5:${violation}`]],
  [
    "object-member.mjs",
    [
      `4:${violation}`,
      `6:${violation}`,
      `11:${violation}`,
      `13:${violation}`,
      `17:${unknown}`,
      `23:${unknown}`,
      `26:${violation}`,
      `28:${violation}`,
      `32:${unknown}`,
      `34:${unknown}`,
      `38:${unknown}`,
      `40:${violation}`,
      `44:${violation}`,
      `49:${unknown}`,
      `53:${violation}`,
      `57:${violation}`,
      `66:${unknown}`,
      `70:${unknown}`,
      `74:${violation}`,
      `78:${unknown}`,
      `82:${unknown}`,
      `87:${violation}`,
      `92:${unknown}`,
      `99:${unknown}`,
      `110:${unknown}`,
      `116:${unknown}`,
      `120:${violation}`,
      `122:${violation}`,
      `130:${unknown}`,
      `134:${unknown}`,
      `139:${violation}`,
      `143:${unknown}`,
      `148:${violation}`,
      `152:${unknown}`,
      `156:${unknown}`,
      `163:${violation}`,
      `171:${unknown}`,
      `182:${unknown}`,
      `188:${unknown}`,
      `195:${unknown}`,
      `199:${unknown}`,
      `202:${unknown}`,
      `206:${unknown}`,
      `210:${unknown}`,
      `216:${unknown}`,
      `219:${unknown}`,
      `224:${unknown}`,
      `227:${unknown}`,
      `231:${unknown}`,
      `237:${unknown}`,
      `242:${unknown}`,
      `249:${unknown}`,
      `255:${unknown}`,
      `258:${unknown}`,
      `262:${unknown}`,
      `266:${unknown}`,
      `269:${violation}`,
      `274:${unknown}`,
      `280:${unknown}`,
      `288:${unknown}`,
      `293:${unknown}`,
      `309:${unknown}`,
    ],
  ],
  ["other-library.mjs", []],
  ["param-call.mjs", [`8:${unknown}`, `12:${unknown}`, `19:${violation}`, `22:${violation}`]],
  ["parameter.mjs", [`2:${unknown}`]],
  [
    "param-pattern.mjs",
    [
      `4:${unknown}`,
      `10:${unknown}`,
      `16:${unknown}`,
      `22:${unknown}`,
      `27:${unknown}`,
      `34:${unknown}`,
      `36:${unknown}`,
      `49:${unknown}`,
    ],
  ],
  ["reassigned-binding.mjs", [`9:${unknown}`, `13:${unknown}`, `17:${unknown}`]],
  ["recursive-class.mjs", [`4:${unknown}`, `6:${unknown}`, `10:${violation}`]],
  ["reassigned.mjs", [`8:${unknown}`]],
  ["short-destructure.mjs", [`2:${unknown}`]],
  ["require-call.cjs", [`1:${violation}`, `4:${unknown}`]],
  ["require-local.cjs", []],
  [
    "module-default.cjs",
    [`3:${unknown}`, `6:${unknown}`, `12:${unknown}`, `15:${unknown}`, `18:${violation}`],
  ],
  ["require-member.cjs", [`3:${violation}`]],
  ["require-opaque.cjs", [`3:${unknown}`]],
  ["require.cjs", [`2:${violation}`]],
  ["responses.mjs", []],
  ["rest.mjs", [`4:${unknown}`, `5:${unknown}`, `6:${unknown}`, `9:${unknown}`]],
  ["shadow.mjs", [`3:${violation}`, `9:${unknown}`]],
  ["short-tail.mjs", []],
  [
    "shapes.mjs",
    [
      `17:${unknown}`,
      `18:${unknown}`,
      `19:${unknown}`,
      `26:${violation}`,
      `28:${violation}`,
      `29:${violation}`,
      `31:${violation}`,
      `33:${violation}`,
      `35:${unknown}`,
      `38:${unknown}`,
      `41:${unknown}`,
      `45:${unknown}`,
      `53:${unknown}`,
      `58:${unknown}`,
      `61:${unknown}`,
      `62:${unknown}`,
      `65:${unknown}`,
    ],
  ],
  ["shapes.jsx", []],
  ["string-directive.mjs", [`5:${violation}`]],
  ["super-factory.mjs", [`9:${unknown}`, `17:${unknown}`, `26:${unknown}`, `32:${unknown}`]],
  ["suppression-file.mjs", []],
  [
    "write-alias-review.ts",
    [
      `11:${unknown}`,
      `15:${unknown}`,
      `22:${unknown}`,
      `28:${unknown}`,
      `40:${unknown}`,
      `47:${unknown}`,
    ],
  ],
  [
    "getter-default.mjs",
    [
      `5:${unknown}`,
      `8:${violation}`,
      `17:${violation}`,
      `25:${unknown}`,
      `33:${unknown}`,
      `34:${unknown}`,
      `41:${violation}`,
      `42:${violation}`,
      `48:${unknown}`,
      `54:${unknown}`,
      `60:${violation}`,
      `73:${unknown}`,
      `76:${violation}`,
      `80:${unknown}`,
      `89:${violation}`,
      `95:${unknown}`,
      `101:${unknown}`,
    ],
  ],
  ["suppressions.mjs", [`7:${violation}`]],
];

const snapshotFixtures = [
  "indexed-module-depth.mjs",
  "require-iterable-write.cjs",
  "array-index.mjs",
  "array-index-review.mjs",
  "conditional-loop-review.mjs",
  "for-of-array-siblings.mjs",
  "iterable-alias-depth.mjs",
  "iterable-boundaries.mjs",
  "loop-sibling-writes-review.mjs",
  "nested-iterable-review.mjs",
];

describe(id, () => {
  it("selects matching write buckets for concrete and wildcard queries", () => {
    const rootWrite = { path: [] };
    const computedWrite = { path: [null, "chat"] };
    const rows = Array.from({ length: 8_000 }, (_, index) => ({
      path: [String(index), "label"],
    }));
    const index = indexWrites([rootWrite, computedWrite, ...rows]);
    for (const [offset, row] of rows.entries()) {
      assert.deepEqual(writesMatchingPrefix(index, [String(offset), "chat"], null), [
        rootWrite,
        computedWrite,
        row,
      ]);
    }
    assert.deepEqual(writesMatchingPrefix(index, ["8192", "chat"], null), [
      rootWrite,
      computedWrite,
    ]);
    const indexedOnly = indexWrites(rows);
    assert.deepEqual(writesMatchingPrefix(indexedOnly, ["0", "chat"], null), [rows[0]]);
    assert.deepEqual(writesMatchingPrefix(indexedOnly, ["8192", "chat"], null), []);
    assert.equal(writesMatchingPrefix(index, [null, "chat"], null).length, rows.length + 2);
    assert.equal(writesMatchingPrefix(index, ["length"], rows.length).length, rows.length + 2);
  });

  it("inspects a fixed number of writes for a concrete row as disjoint writes grow", () => {
    function inspectedWrites(disjointCount) {
      let inspected = 0;
      function write(path) {
        return {
          get path() {
            inspected += 1;
            return path;
          },
        };
      }
      const disjoint = Array.from({ length: disjointCount }, (_, index) =>
        write([String(index + 1), "label"]),
      );
      const index = indexWrites([
        write([]),
        write([null, "chat"]),
        write(["0", "label"]),
        ...disjoint,
      ]);
      inspected = 0;
      for (const candidate of writesMatchingPrefix(index, ["0", "chat"], null)) {
        assert.ok(candidate.path);
      }
      return inspected;
    }
    assert.equal(inspectedWrites(0), 3);
    assert.equal(inspectedWrites(8_000), 3);
  });

  for (const [name, expected] of cases) {
    it(`reports ${name}`, () => {
      assert.deepEqual(hits(name), expected);
    });
  }

  it("reads the package and the chain from options", () => {
    assert.deepEqual(hits("custom-module.mjs", { modules: ["@acme/openai"] }), [`4:${violation}`]);
    assert.deepEqual(hits("custom-module.mjs", { modules: ["@acme/-sdk"] }), [`7:${violation}`]);
    assert.deepEqual(
      hits("local-module.mjs", { modules: ["openai", "./client.mjs", "#sdk-client"] }),
      [],
    );
    assert.deepEqual(
      hits("responses.mjs", { modules: ["openai"], chain: ["responses", "create"] }),
      [`4:${violation}`],
    );
    assert.equal(
      check("responses.mjs", { modules: ["openai"], chain: ["responses", "create"] })[0].message,
      "Remove the prohibited responses.create access or use the project's approved alternative.",
    );
    assert.equal(
      check("client.mjs", { modules: ["openai"], message: "Use client.responses.create." })[0]
        .message,
      "Use client.responses.create.",
    );
    assert.match(check("parameter.mjs")[0].message, /was not checked/);
    assert.deepEqual(
      hits("short-tail.mjs", { modules: ["openai"], chain: ["chat", "completions", "create"] }),
      [`2:${unknown}`],
    );
  });

  it("is opt-in and rejects a config that names no package", () => {
    assert.equal(plugin.configs.recommended.rules[`no-mistakes/${id}`], undefined);
    assert.equal(plugin.configs.strict.rules[`no-mistakes/${id}`], undefined);
    assert.equal(plugin.rules[id].meta.fixable, undefined);
    assert.equal(plugin.rules[id].meta.docs.recommended, false);
    assert.throws(() => check("responses.mjs", {}), /modules/);
    assert.deepEqual(
      lint(
        fixture(`${id}/parameter.mjs`),
        { [`no-mistakes/${id}`]: "error" },
        resolve(root, "parameter.mjs"),
      ),
      [],
    );
    assert.throws(() => check("responses.mjs", { modules: [] }), Error);
    assert.throws(() => check("responses.mjs", { modules: ["openai "] }), Error);
    assert.throws(() => check("responses.mjs", { modules: ["openai"], message: "   " }), Error);
  });

  it("pins fixture diagnostics", async () => {
    const rows = [
      ...[...cases.map(([name]) => name), ...snapshotFixtures].map((name) => ({
        name,
        file: name,
        options: modules,
      })),
      {
        name: "configured package",
        file: "custom-module.mjs",
        options: { modules: ["@acme/openai"] },
      },
      {
        name: "configured scoped package with a leading hyphen",
        file: "custom-module.mjs",
        options: { modules: ["@acme/-sdk"] },
      },
      {
        name: "responses chain",
        file: "responses.mjs",
        options: { modules: ["openai"], chain: ["responses", "create"] },
      },
      {
        name: "short tail",
        file: "short-tail.mjs",
        options: { modules: ["openai"], chain: ["chat", "completions", "create"] },
      },
      {
        name: "custom message",
        file: "client.mjs",
        options: { modules: ["openai"], message: "Use client.responses.create." },
      },
    ].map((item) => ({
      ...item,
      findings: pluginFindings(fixture(`${id}/${item.file}`), id, item.options, item.file),
    }));
    await expect(snapshotDocument(snapshotCases(rows))).toMatchFileSnapshot(
      "./snapshots/openai-no-chat-completions.snap",
    );
  });

  for (const [name, expected] of [...cases, ...snapshotFixtures.map((name) => [name])]) {
    it(`has actual Oxlint parity for ${name}`, () => {
      const result = spawnSync(
        process.execPath,
        [
          resolve(__dirname, "../../../node_modules/oxlint/bin/oxlint"),
          "--config",
          resolve(root, ".oxlintrc.json"),
          "--format",
          "json",
          resolve(root, name),
        ],
        { encoding: "utf8" },
      );
      const diagnostics = oxlintFindings(JSON.parse(result.stdout).diagnostics)
        .filter((item) => item.code === `no-mistakes(${id})`)
        .map(({ line, message }) => `${line}:${message}`);
      const messages = {
        [violation]: "Use the Responses API (responses.create) instead of chat.completions.",
        [unknown]:
          "Could not tell whether this value comes from the configured SDK, so `chat.completions` was not checked.",
      };
      const expectedDiagnostics = expected
        ? expected.map((entry) => {
            const [line, kind] = entry.split(":");
            return `${line}:${messages[kind]}`;
          })
        : check(name).map(({ line, message }) => `${line}:${message}`);
      assert.equal(result.status === 0 ? 0 : 1, expectedDiagnostics.length ? 1 : 0, result.stderr);
      assert.deepEqual(diagnostics.toSorted(), expectedDiagnostics.toSorted());
    });
  }
});
