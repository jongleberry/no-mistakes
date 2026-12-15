export function unrelated() {}

const preset = { test: { name: "type-only" } };
export type { preset as project };
