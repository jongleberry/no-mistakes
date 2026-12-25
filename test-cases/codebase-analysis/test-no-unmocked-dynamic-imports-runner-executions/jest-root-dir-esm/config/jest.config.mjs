import path from "node:path";
import { fileURLToPath } from "node:url";
const __dirname = path.dirname(fileURLToPath(import.meta.url));
export default { rootDir: path.join(__dirname, ".."), testMatch: ["<rootDir>/tests/**/*.test.mts"], setupFilesAfterEnv: ["<rootDir>/tests/setup.mts"] };
