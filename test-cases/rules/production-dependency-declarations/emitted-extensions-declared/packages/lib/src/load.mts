import limit from "p-limit";

export const load = limit(4);
