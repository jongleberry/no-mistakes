import { globSync } from "glob";
import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const root = mkdtempSync(join(tmpdir(), "glob-"));
const cwd = join(root, "first") || join(root, "second");
globSync(["**/*.json"], { cwd });

function scan(pattern: string | undefined) {
  return globSync([pattern ?? "src/*.ts"]);
}
scan("test-cases/*.ts");

function scanWithSuffix(pattern: string) {
  return globSync([join(pattern, "*.ts")]);
}
scanWithSuffix(join(process.cwd(), "src"));

function scanSpread(patterns: string[]) {
  return globSync([...patterns], { cwd: root });
}
scanSpread(["{../src,local}/*.ts"]);
