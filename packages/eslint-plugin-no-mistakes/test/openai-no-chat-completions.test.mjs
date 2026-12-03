// no-mistakes-disable-file test-correspondence: ESLint rule implementation lives in src/rules/openai-no-chat-completions.js
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { pluginFindings, snapshotCases, snapshotDocument } from "./diagnostic-snapshot.mjs";
import { fixture, lint, plugin, __dirname } from "./helpers.mjs";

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
    ],
  ],
  ["bind-call.mjs", [`5:${violation}`, `9:${unknown}`]],
  ["call-result.mjs", [`4:${unknown}`, `5:${violation}`]],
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
  ["conditional.mjs", [`6:${unknown}`, `8:${violation}`, `10:${unknown}`, `12:${violation}`]],
  [
    "constructor-alias.mjs",
    [
      `8:${unknown}`,
      `12:${unknown}`,
      `18:${unknown}`,
      `24:${unknown}`,
      `28:${violation}`,
      `35:${unknown}`,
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
      `256:${violation}`,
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
  ["dynamic.mjs", [`6:${unknown}`, `7:${unknown}`, `10:${unknown}`]],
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
      `100:${unknown}`,
      `104:${violation}`,
      `113:${unknown}`,
      `118:${unknown}`,
      `126:${unknown}`,
      `130:${unknown}`,
      `137:${unknown}`,
      `142:${unknown}`,
      `149:${unknown}`,
      `160:${unknown}`,
      `165:${violation}`,
      `171:${unknown}`,
      `177:${violation}`,
    ],
  ],
  ["import-equals.ts", [`4:${violation}`, `5:${violation}`, `6:${violation}`]],
  ["local-module.mjs", []],
  ["local-object.mjs", [`6:${unknown}`]],
  ["object-numeric-keys.mjs", [`8:${violation}`, `10:${violation}`, `13:${unknown}`]],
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
      `11:${unknown}`,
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
  ["suppressions.mjs", [`7:${violation}`]],
];

describe(id, () => {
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
      "Use the Responses API (responses.create) instead of responses.create.",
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
    assert.throws(() => check("responses.mjs", { modules: [] }), /fewer than 1 items/);
    assert.throws(() => check("responses.mjs", { modules: ["openai"], message: "   " }), /pattern/);
  });

  it("reports branching trace diagnostics and leaves unrelated code quiet", () => {
    const source = [
      'import OpenAI from "openai";',
      "const flag = true;",
      "const a0 = new OpenAI();",
      "const a1 = flag ? a0 : a0;",
      "const a2 = flag ? a1 : a1;",
      "const a3 = flag ? a2 : a2;",
      "a3.chat.completions.create({});",
      "const b0 = new OpenAI();",
      "const b1 = flag ? b0 : b0;",
      "const b2 = flag ? b1 : b1;",
      "const b3 = flag ? b2 : b2;",
      "const b4 = flag ? b3 : b3;",
      "const b5 = flag ? b4 : b4;",
      "const b6 = flag ? b5 : b5;",
      "b6.chat.completions.create({});",
      "b4.chat.completions.create({});",
      "b3.chat.completions.create({});",
      "const c0 = new OpenAI();",
      "const c1 = flag ? c0 : c0;",
      "const c2 = flag ? c1 : c1;",
      "const c3 = flag ? c2 : c2;",
      "const c4 = flag ? c3 : c3;",
      "c2.chat.completions.create({});",
      "c4.chat.completions.create({});",
      "function leaf(k) { if (k === 1) return new OpenAI(); return new OpenAI(); }",
      "function outer(k) { if (k === 1) return leaf(1); return leaf(2); }",
      "outer(0).chat.completions.create({});",
      "function mixed(x) { if (x) return x; return new OpenAI(); }",
      "mixed(flag).chat.completions.create({});",
      "const arrowClient = () => new OpenAI();",
      "arrowClient().chat.completions.create({});",
      "const p0 = { client: {} };",
      "let p1 = p0; p1 = p0;",
      "let p2 = p1; p2 = p1;",
      "let p3 = p2; p3 = p2;",
      "let p4 = p3; p4 = p3;",
      "let p5 = p4; p5 = p4;",
      "let p6 = p5; p6 = p5;",
      "let p7 = p6; p7 = p6;",
      "void p7;",
      "const { client: { chat: { completions: budgeted } } } = p0;",
      "budgeted.create({});",
      "const { completions: exact } = a0.chat.completions;",
      "void exact;",
      "for (const [{ completions: sdkIter }] of flag ? [[new OpenAI()]] : [[new OpenAI()]]) {",
      "  void sdkIter;",
      "}",
      "export function unrelated(req, entries) {",
      "  const { id, 0: first } = req;",
      "  const [head, ...tail] = entries;",
      "  for (const [k, v] of entries) { void k; void v; }",
      "  for (const item of entries) { void item; }",
      "  return req.items.map((x) => x.name).join(id ?? first ?? head ?? tail);",
      "}",
    ].join("\n");
    const messages = lint(
      source,
      { [`no-mistakes/${id}`]: ["error", modules] },
      resolve(root, "client.mjs"),
    );
    assert.deepEqual(
      messages.map((m) => `${m.line}:${m.messageId}`),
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
    );
  });

  it("pins fixture diagnostics", async () => {
    const rows = [
      ...cases.map(([name]) => ({ name, file: name, options: modules })),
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

  for (const [name, expected] of cases) {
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
      assert.equal(result.status === 0 ? 0 : 1, expected.length ? 1 : 0, result.stderr);
      const diagnostics = JSON.parse(result.stdout).diagnostics.filter((item) =>
        item.code?.includes(id),
      );
      assert.equal(diagnostics.length, expected.length, result.stdout);
    });
  }
});
