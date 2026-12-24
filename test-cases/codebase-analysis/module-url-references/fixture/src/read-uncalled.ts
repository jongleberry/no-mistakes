import { readFileSync } from "node:fs";

export const label = "Gallery";

{
  const legacyLogo = () => readFileSync(new URL("./logo.svg", import.meta.url), "utf8");
}
