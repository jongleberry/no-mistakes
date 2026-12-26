import { EXTERNAL } from "./shared";

const ASH = "ash";
const undefined = ASH;
declare const flag: boolean;
declare function choose(): string;
enum Tree { Ash = "ash" }
export const TREES = ["oak", undefined, ["elm"]] as const;
export const ROWS = [{ a: "oak" }, { a: ASH }];
export const RECORDS = { x: { a: "old" }, ["x"]: { a: "oak" }, y: { a: ASH } };
export const LABELS = { x: "oak", y: "ash" };
export const X = { a: ["oak", "ash"] } as const;
export const COMPUTED = { x: { a: "oak" }, [EXTERNAL]: { a: "ash" } };
export const LIST = [{ a: ["oak", "ash"] }];
export const VALUES = { x: "oak", y: ASH };
export const MIX = [
  "oak",
  Tree.Ash,
  flag ? "ash" : "elm",
  choose(),
  `tree-${ASH}`,
  ...TREES,
  EXTERNAL,
];
