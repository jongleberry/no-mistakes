export default () => { const c = { testMatch: ["<rootDir>/known/**/*.test.js"], setupFilesAfterEnv: ["<rootDir>/test/setup.ts"] }; fix(c); return c; };
