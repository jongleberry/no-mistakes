function patterns() { return [] }
export default { test: { includeSource: ["src/first.ts", ...patterns(), "src/last.ts"] } }
