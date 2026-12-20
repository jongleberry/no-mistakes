export const based = import.meta.glob(["./*.ts", "!./private.ts"], { base: "./routes", eager: true })
