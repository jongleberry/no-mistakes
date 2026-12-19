// Regenerates the copies of every skill's SKILL.md that the `no-mistakes` crate embeds, so
// `no-mistakes skill <name>` works from a published crate (crates.io packages cannot reach files
// outside the crate directory).
//
//   node scripts/skill-bundles.cjs          # report copies that differ from their source skill
//   node scripts/skill-bundles.cjs --write  # regenerate every copy
//
// scripts/skill-bundles.cjs runs `main` from this module.
//
// Every directory under plugins/*/skills/ that holds a SKILL.md gets a byte-for-byte copy at
// crates/no-mistakes/skills/<name>/SKILL.md. The check fails when a copy is missing or stale,
// and when a copy has no source skill. The skill's references/ files are not copied.
// skill-bundles.test.js runs the check, so a SKILL.md edit fails CI until the copy is
// regenerated with `--write`.
const fs = require("node:fs");
const path = require("node:path");

const repoRoot = path.join(__dirname, "..", "..", "..");
const bundleRoot = "crates/no-mistakes/skills";

// Maps each skill name to the repository path of its source SKILL.md.
function sourceSkills(root = repoRoot) {
  const sources = new Map();
  const plugins = path.join(root, "plugins");
  for (const plugin of fs.readdirSync(plugins, { withFileTypes: true })) {
    const skills = path.join(plugins, plugin.name, "skills");
    if (!plugin.isDirectory() || !fs.existsSync(skills)) continue;
    for (const skill of fs.readdirSync(skills, { withFileTypes: true })) {
      const file = `plugins/${plugin.name}/skills/${skill.name}/SKILL.md`;
      if (skill.isDirectory() && fs.existsSync(path.join(root, file))) {
        sources.set(skill.name, file);
      }
    }
  }
  return sources;
}

// Compares the bundle with the sources. Each problem names the copy file and says what is wrong;
// `expected` is the text to write (absent when the copy has no source).
function check(root = repoRoot) {
  const sources = sourceSkills(root);
  const problems = [];
  for (const [name, source] of [...sources].sort()) {
    const file = `${bundleRoot}/${name}/SKILL.md`;
    const expected = fs.readFileSync(path.join(root, source), "utf8");
    const copy = path.join(root, file);
    if (!fs.existsSync(copy)) {
      problems.push({ file, problem: `is missing; copy of ${source}`, expected });
    } else if (fs.readFileSync(copy, "utf8") !== expected) {
      problems.push({ file, problem: `differs from ${source}`, expected });
    }
  }
  const bundle = path.join(root, bundleRoot);
  for (const entry of fs.existsSync(bundle) ? fs.readdirSync(bundle) : []) {
    if (!sources.has(entry)) {
      problems.push({
        file: `${bundleRoot}/${entry}`,
        problem: "has no skill directory under plugins/*/skills/; remove it",
        remove: true,
      });
    }
  }
  return { count: sources.size, problems };
}

// Runs the check (or `--write`) against `root` and returns the process exit code.
function main(argv, root = repoRoot, log = console.log) {
  const { count, problems } = check(root);
  if (argv.includes("--write")) {
    for (const p of problems) {
      const target = path.join(root, p.file);
      if (p.remove) fs.rmSync(target, { recursive: true });
      else {
        fs.mkdirSync(path.dirname(target), { recursive: true });
        fs.writeFileSync(target, p.expected);
      }
    }
    log(`regenerated ${problems.length} of ${count} bundled skills`);
    return 0;
  }
  for (const p of problems) log(`${p.file}: ${p.problem}`);
  log(`${problems.length} of ${count} bundled skills need attention`);
  return problems.length ? 1 : 0;
}

module.exports = { bundleRoot, check, main, sourceSkills };
