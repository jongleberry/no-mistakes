function workers() { return 2; }
const make = () => { const maxWorkers = workers(); return { maxWorkers, testMatch: ["<rootDir>/known/**/*.test.js"], setupFilesAfterEnv: ["<rootDir>/test/setup.ts"] }; };
export default make;
