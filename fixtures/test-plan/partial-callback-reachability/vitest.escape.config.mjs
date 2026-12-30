export default () => { const c = { test: { include: ["known/**/*.test.js"], setupFiles: ["./test/setup.ts"] } }; fix(c); return c; };
