export default async () => { const c = await createJestConfig({ setupFilesAfterEnv: ["<rootDir>/test/setup.ts"] })(); return { ...c, testMatch: ["<rootDir>/known/**/*.test.js"] }; };
