import { resolve } from "node:path";

export default { test: { root: resolve(__dirname, "sub"), include: ["src/**/*.test.ts"] } };
