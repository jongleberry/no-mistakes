const helper = () => true;
export const load = () => import("./dep");
export const other = () => helper();
