import { fileURLToPath } from "node:url";

const __dirname = fileURLToPath(new URL(".", import.meta.url));

export default { rootDir: __dirname, setupFilesAfterEnv: ["<rootDir>/jest.setup.js"] };
