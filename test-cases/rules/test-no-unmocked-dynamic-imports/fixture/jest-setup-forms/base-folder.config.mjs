import base from "./config/jest.base.mjs";

export default { ...base, testMatch: ["<rootDir>/web/**/*.check.ts"], setupFilesAfterEnv: ["<rootDir>/jest.setup.js"] };
