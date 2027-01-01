const more = () => ["extra.ts"]
export default { test: { include: ["**/*.test.ts", ...more()] } }
