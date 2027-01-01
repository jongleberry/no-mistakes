export default () => { const c = { testMatch: ["<rootDir>/known/**/*.test.js"], setupFilesAfterEnv: ["<rootDir>/test/setup.ts"] }; const holder = { child: c }; fix(holder); return c; };
