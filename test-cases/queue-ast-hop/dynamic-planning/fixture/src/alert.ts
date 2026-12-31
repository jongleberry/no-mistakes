import { alerts } from "./jobs";
export const enqueue = (kind: string) => alerts.add(kind, {});
