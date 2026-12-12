import { globSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

globSync(["assets/migrations/*.sql", "assets/migrations/*.json"], { cwd: import.meta.dirname });
globSync(["assets/migrations/*.sql", "src/*.ts"], { cwd: import.meta.dirname });

function mixedAssets(pattern: string) {
  const root = mkdtempSync(join(tmpdir(), "assets-"));
  return globSync([join(root, pattern), "assets/migrations/*.sql"], { cwd: import.meta.dirname });
}

mixedAssets("*.ts");
