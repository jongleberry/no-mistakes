import { fileURLToPath } from "node:url";
export default {
  test: {
    include: ["owner.test.ts"],
    setupFiles: [fileURLToPath(new URL("../shared/setup.ts", import.meta.url))],
  },
};
