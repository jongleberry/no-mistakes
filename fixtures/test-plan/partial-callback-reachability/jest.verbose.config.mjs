export default async () => { const verbose = process.env.CI === "true"; return { verbose, testMatch: ["<rootDir>/known/**/*.test.js"], setupFilesAfterEnv: ["<rootDir>/test/setup.ts"] }; };
