import path from "node:path";
export default { moduleNameMapper: { "^@/(.*)$": path.resolve(import.meta.dirname, "src/$1") } };
