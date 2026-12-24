import { writeFileSync } from "node:fs";

export const saveReport = (report: object): void =>
  writeFileSync(new URL("./report.json", import.meta.url), JSON.stringify(report));
