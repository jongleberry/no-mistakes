import { knownQueue } from "./known";

export const run = (id: string) => knownQueue.add("run", { id }, { attempts: 2 });
