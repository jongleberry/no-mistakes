import { fileURLToPath } from "node:url";

export default {
  resolve: {
    alias: {
      assets: fileURLToPath(new URL("./src/assets", import.meta.url)),
    },
  },
};
