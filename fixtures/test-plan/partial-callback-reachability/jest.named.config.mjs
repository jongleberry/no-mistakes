export default function make() { console.log("start"); return { testMatch: ["<rootDir>/known/**/*.test.js"], setupFilesAfterEnv: ["<rootDir>/test/setup.ts"] }; }
