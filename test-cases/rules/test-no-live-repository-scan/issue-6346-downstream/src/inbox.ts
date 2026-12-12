import { readdir } from "node:fs/promises";

export function scanInbox(settings: { localDir: string }) {
  return readdir(settings.localDir);
}

export { default } from "node:path";
