export default ({ mode }) => { if (mode === "a") return { test: { include: ["known/**/*.test.js"], setupFiles: ["./test/setup.ts"] } }; else return { test: { include: ["extra/*.test.js"] } }; };
