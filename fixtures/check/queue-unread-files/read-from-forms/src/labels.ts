import { labelQueue } from "./label-list";

export const print = (id: string) => labelQueue.add("print", { id });
