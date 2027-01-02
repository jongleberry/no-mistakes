import { Broadcast } from "./lib";
export const exported = new Broadcast("owned");
export function build() { return new Broadcast("events"); }
