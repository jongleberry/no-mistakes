import { mail } from "./jobs";
export const enqueue = (kind: string) => mail.add(kind, {});
