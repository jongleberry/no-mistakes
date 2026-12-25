import base from "./config/jest.base.mjs";

export default { ...base, testMatch: ["<rootDir>/src/**/*.check.js"] };
