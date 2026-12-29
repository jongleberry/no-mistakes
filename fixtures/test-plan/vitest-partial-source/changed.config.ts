const sources = ["src/first.ts"]
sources.push("src/more.ts")
export default { test: { includeSource: [...sources, "src/last.ts"] } }
