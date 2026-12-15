import type {
  FiniteSetComparison,
  TypeScriptLiteralSet,
  TypeScriptLiteralSetKind,
  TypeScriptLiteralSetOptions,
} from "no-mistakes";

const kind: TypeScriptLiteralSetKind = "ts-literal-union";
const pigments: TypeScriptLiteralSet = {
  name: "pigments",
  kind,
  file: "palette.ts",
  target: "Pigment",
  excludeValues: ["primer"],
};
const comparison: FiniteSetComparison = { left: "pigments", right: "swatches" };
export const options: TypeScriptLiteralSetOptions = {
  sets: [
    pigments,
    { name: "swatches", kind: "ts-const-object-values", file: "swatches.ts", target: "colors" },
  ],
  comparisons: [comparison],
};
