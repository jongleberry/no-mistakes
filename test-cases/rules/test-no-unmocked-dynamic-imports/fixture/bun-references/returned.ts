export const load = () => import("./dep");
const enabled = () => true;
export const pick = () => enabled() ? load : undefined;
