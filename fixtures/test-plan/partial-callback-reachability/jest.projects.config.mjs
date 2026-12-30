export default () => { const projects = [{ testMatch: ["<rootDir>/known/**/*.test.js"], setupFilesAfterEnv: ["<rootDir>/test/setup.ts"] }]; console.log("start"); return { projects }; };
