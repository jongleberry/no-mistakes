export const rooted = import.meta.glob(["/**/.nested/*.ts", "!/routes/.nested/page.ts"])
export const file = import.meta.glob("/routes/.hidden.ts")
