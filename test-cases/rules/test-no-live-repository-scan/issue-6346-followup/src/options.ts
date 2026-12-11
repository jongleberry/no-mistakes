import { readdir } from "node:fs/promises";
export function scanInbox(settings: { localDir: string }) {
  return readdir(settings.localDir);
}
export default function inboxLabel(label: string) {
  return label.trim();
}
