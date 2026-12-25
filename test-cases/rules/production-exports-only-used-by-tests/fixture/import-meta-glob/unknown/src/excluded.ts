// The matches of the first pattern count as loaded, so `title` is not test-only.
export const pages = import.meta.glob(["./pages/*.ts", "!@pages/draft.ts"]);
