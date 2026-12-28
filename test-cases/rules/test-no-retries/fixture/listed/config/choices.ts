import { build } from "external-config";

export const choose = () => {
  if (process.env.CI) return { test: { retry: 3 } };
  return build({});
};
