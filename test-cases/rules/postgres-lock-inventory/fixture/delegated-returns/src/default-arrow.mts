import lock from "./frag.mts";

const inner = () => lock;
export const pick = () => inner();
