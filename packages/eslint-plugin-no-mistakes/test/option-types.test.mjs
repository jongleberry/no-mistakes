import { resolve } from "node:path";
import ts from "typescript";
import { expect, it } from "vitest";
import { __dirname } from "./helpers.mjs";

it("checks the exported rule option types", () => {
  const program = ts.createProgram(
    [
      resolve(__dirname, "option-types.ts"),
      resolve(__dirname, "option-types-plugin-surface.ts"),
      resolve(__dirname, "option-types-error-await-pagination.ts"),
      resolve(__dirname, "option-types-unanalyzable.ts"),
      resolve(__dirname, "option-types-config-mirror.ts"),
      resolve(__dirname, "option-types-postgres-correlated.ts"),
      resolve(__dirname, "option-types-postgres-end-helper.ts"),
      resolve(__dirname, "option-types-playwright-absence.ts"),
      resolve(__dirname, "option-types-unfailable.ts"),
      resolve(__dirname, "option-types-member-bans.ts"),
    ],
    {
      noEmit: true,
      skipLibCheck: true,
      strict: true,
      module: ts.ModuleKind.NodeNext,
      moduleResolution: ts.ModuleResolutionKind.NodeNext,
      target: ts.ScriptTarget.ES2022,
    },
  );
  const diagnostics = ts.getPreEmitDiagnostics(program);
  expect(
    diagnostics.map((entry) => ts.flattenDiagnosticMessageText(entry.messageText, "\n")),
  ).toEqual([]);
});
