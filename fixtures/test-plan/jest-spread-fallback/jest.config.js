import cyclic from "./jest.config";
import external from "external-config";

const local = { testMatch: ["**/*.test.ts"] };
const generated = createOptions();
export default {
  ...local,
  ...generated,
  ...getConfig(),
  ...external,
  ...cyclic,
};
