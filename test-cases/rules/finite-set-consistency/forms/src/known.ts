const archived = { slug: "archived" };
const base = { slug: "base" };

export const PLAIN = ["open", "closed", "archived"] as const;
export const FROZEN = Object.freeze(["open", "closed", "archived"] as const);
export const MIXED = ["open", , `closed`, "archived", null, undefined, 3, -1, true, /x/, () => 1];
export const SHORTHAND = { open: 1, closed() {}, archived };
export const LITERAL_KEYS = { "open": 1, ["closed"]: 2, [`archived`]: 3 };
export const FROZEN_KEYS = Object.freeze({ open: 1, closed: 2, archived: 3 });
export const ENTRIES = [
  { slug: "open", render() {} },
  { ...base, slug: `closed` },
  Object.freeze({ slug: "archived" }),
  { label: "no slug" },
  "no object",
];
export const META = {
  open: { slug: "open" },
  closed: { nested: { slug: "ignored" }, slug: "closed" },
  archived: { slug: "archived", pattern: /}/ },
  untitled: { slug: undefined },
};
export type Union = "open" | ("closed" | `archived`) | null | undefined | 3;
export function load() {
  const LOCAL = ["open", "closed", "archived"];
  return LOCAL;
}
export namespace Legacy {
  // type Nested = "legacy"
  export type Nested =
    | "open"

    // | "legacy"
    | 'clo\x73ed' /* "example" */
    | "archived"
  export const label = "type Nested = 'quoted'"
}
