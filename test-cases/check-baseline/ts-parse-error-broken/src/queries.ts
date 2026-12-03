import { execute } from "@example/db";

declare function dynamicSql(): string;

export function run() {
  // no-mistakes-unanalyzable: Existing dynamic wrapper.
  execute(dynamicSql());
  return execute(dynamicSql());
}

export const broken;
