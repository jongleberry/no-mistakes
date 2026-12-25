const BETA = "beta";
const CHAIN_A = "beta";
const CHAIN_B = CHAIN_A as const;
const TPL = `beta`;
const id = <T,>(x: T) => x;
const WRAPPED = id("beta");

export const ARRAY_WITH_CONST = ["alpha", BETA] as const;
export const ARRAY_WITH_CHAIN = ["alpha", CHAIN_B] as const;
export const ARRAY_WITH_TPL = ["alpha", TPL] as const;
export const ARRAY_WITH_HELPER = ["alpha", WRAPPED] as const;
export const ARRAY_PROP_WITH_CONST = [{ slug: "alpha" }, { slug: BETA }] as const;
export const OBJ_PROP_WITH_CONST = {
  a: { slug: "alpha" },
  b: { slug: BETA },
} as const;
