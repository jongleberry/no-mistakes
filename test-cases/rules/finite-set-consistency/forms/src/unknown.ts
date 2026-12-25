import { ARCHIVED, DEFAULTS, MORE, type Extra } from "./shared";

export const IDENTIFIER = ["open", "closed", ARCHIVED] as const;
export const SPREAD = ["open", "closed", ...MORE] as const;
export const CALL = MORE.concat("open");
export const ENTRIES = [{ slug: "open" }, { slug: "closed" }, { slug: ARCHIVED }];
export const SPREAD_ENTRY = [{ slug: "open" }, { slug: "closed", ...DEFAULTS }];
export const GETTER_ENTRY = [{ slug: "open" }, { get slug() { return ARCHIVED; } }];
export const COMPUTED_ENTRY = [{ slug: "open" }, { [ARCHIVED]: "closed" }];
export const KEYS = { open: 1, closed: 2, [ARCHIVED]: 3 };
export const SPREAD_KEYS = { open: 1, closed: 2, ...DEFAULTS };
export const META = { open: { slug: "open" }, closed: { slug: "closed" }, archived: DEFAULTS };
export type Aliased = "open" | "closed" | Extra;
export type FromArray = (typeof MORE)[number];
export const TEMPLATE = ["open", "closed", `${ARCHIVED}`] as const;
