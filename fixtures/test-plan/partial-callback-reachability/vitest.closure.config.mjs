export default () => { const c = { test: { include: ["known/**/*.test.js"], setupFiles: ["./test/setup.ts"] } }; function touch() { c.test.include.push("extra/*.test.js"); } touch(); return c; };
