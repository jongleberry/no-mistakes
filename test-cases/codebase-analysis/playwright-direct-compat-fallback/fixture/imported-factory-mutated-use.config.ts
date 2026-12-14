import { makeConfig } from "./imported-factory-mutated-use-helper";

export default {
  use: { baseURL: "https://root.invalid", testIdAttribute: "data-root" },
  ...makeConfig(),
};
