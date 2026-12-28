import { build } from "external-config";

export function browser(options) {
  return build({ ...options, retries: 2 });
}

export const unused = () => build({});
export const version = 1;
export type Mode = "ci" | "local";
