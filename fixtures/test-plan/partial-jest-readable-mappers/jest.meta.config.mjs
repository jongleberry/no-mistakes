import path from "node:path";
export default { moduleNameMapper: { "^@/(.*)$": path.join(import.meta.dirname, "src/$1") } };
