import { listed } from "./listed";

export const pack = (id: string) => listed.add("pack", { id }, { attempts: 3 });
