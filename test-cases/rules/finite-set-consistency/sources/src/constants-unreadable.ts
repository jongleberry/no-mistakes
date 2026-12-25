import { EXTERNAL } from "./shared";

declare const AMBIENT: "beta";
declare function getValue(): string;

let mutable = "beta";
const dynamicValue = getValue();
const CYCLE_A: string = CYCLE_B;
const CYCLE_B: string = CYCLE_A;
const NON_STRING = 42;
const ENTRY_OBJ = { slug: "beta" };
const SHADOWED = "beta";

export const IMPORTED_CONST = ["alpha", EXTERNAL] as const;
export const LET_CONST = ["alpha", mutable] as const;
export const DYNAMIC_CONST = ["alpha", dynamicValue] as const;
export const AMBIENT_CONST = ["alpha", AMBIENT] as const;
export const CYCLIC_CONST = ["alpha", CYCLE_A] as const;
export const NON_STRING_CONST = ["alpha", NON_STRING] as const;
export const OBJECT_CONST_IN_ARRAY_PROP = [{ slug: "alpha" }, ENTRY_OBJ] as const;

export function scoped() {
  const SHADOWED = dynamicValue;
  const SCOPED_ARR = ["alpha", SHADOWED];
  return SCOPED_ARR;
}
