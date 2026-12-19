const assert = require("node:assert/strict");
const {
  existsSync,
  mkdtempSync,
  mkdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} = require("node:fs");
const { join } = require("node:path");
const os = require("node:os");
const test = globalThis.test || require("node:test").test;
const { bundleRoot, check, main, sourceSkills } = require("./skill-bundles.js");

test("embedded skill copies match plugins/*/skills", () => {
  const { problems } = check();
  const lines = problems.map((problem) => `${problem.file}: ${problem.problem}`);
  assert.deepEqual(
    lines,
    [],
    `The no-mistakes crate embeds copies of every SKILL.md. Regenerate them with \`node scripts/skill-bundles.cjs --write\`, do not hand-edit them:\n${lines.join("\n")}`,
  );
  assert.ok(sourceSkills().size >= 16);
});

test("the check reports a stale copy, a missing copy, and a copy with no skill", () => {
  const root = mkdtempSync(join(process.env.TMPDIR || os.tmpdir(), "skill-bundles-"));
  try {
    const skills = join(root, "plugins", "demo", "skills");
    for (const name of ["alpha", "beta"]) {
      mkdirSync(join(skills, name), { recursive: true });
      writeFileSync(join(skills, name, "SKILL.md"), `---\nname: ${name}\n---\n`);
    }
    // A directory without SKILL.md is not a skill.
    mkdirSync(join(skills, "notes"), { recursive: true });
    mkdirSync(join(root, bundleRoot, "alpha"), { recursive: true });
    writeFileSync(join(root, bundleRoot, "alpha", "SKILL.md"), "stale\n");
    mkdirSync(join(root, bundleRoot, "gone"), { recursive: true });

    const { count, problems } = check(root);
    assert.equal(count, 2);
    assert.deepEqual(
      problems.map(({ file, problem }) => [file, problem]),
      [
        [`${bundleRoot}/alpha/SKILL.md`, "differs from plugins/demo/skills/alpha/SKILL.md"],
        [`${bundleRoot}/beta/SKILL.md`, "is missing; copy of plugins/demo/skills/beta/SKILL.md"],
        [`${bundleRoot}/gone`, "has no skill directory under plugins/*/skills/; remove it"],
      ],
    );
    assert.equal(problems[0].expected, "---\nname: alpha\n---\n");
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("main reports, then regenerates, a stale bundle and exits non-zero only when it differs", () => {
  const root = mkdtempSync(join(process.env.TMPDIR || os.tmpdir(), "skill-bundles-main-"));
  try {
    const skill = join(root, "plugins", "demo", "skills", "alpha");
    mkdirSync(skill, { recursive: true });
    writeFileSync(join(skill, "SKILL.md"), "---\nname: alpha\n---\n");
    mkdirSync(join(root, bundleRoot, "gone"), { recursive: true });

    const lines = [];
    assert.equal(
      main([], root, (line) => lines.push(line)),
      1,
    );
    assert.deepEqual(lines, [
      `${bundleRoot}/alpha/SKILL.md: is missing; copy of plugins/demo/skills/alpha/SKILL.md`,
      `${bundleRoot}/gone: has no skill directory under plugins/*/skills/; remove it`,
      "2 of 1 bundled skills need attention",
    ]);

    const written = [];
    assert.equal(
      main(["--write"], root, (line) => written.push(line)),
      0,
    );
    assert.deepEqual(written, ["regenerated 2 of 1 bundled skills"]);
    assert.equal(
      main([], root, () => {}),
      0,
    );
    assert.equal(
      readFileSync(join(root, bundleRoot, "alpha", "SKILL.md"), "utf8"),
      "---\nname: alpha\n---\n",
    );
    assert.equal(existsSync(join(root, bundleRoot, "gone")), false);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
