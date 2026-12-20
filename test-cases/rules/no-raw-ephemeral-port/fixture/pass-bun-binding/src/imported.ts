import { Bun } from "./mock-bun";

export function startImportedBun() {
  Bun.serve({ port: 0 });
}
