import { fileURLToPath } from "node:url";

export default { rootDir: fileURLToPath(new URL(".", import.meta.url)), setupFilesAfterEnv: ["<rootDir>/jest.setup.js"] };
