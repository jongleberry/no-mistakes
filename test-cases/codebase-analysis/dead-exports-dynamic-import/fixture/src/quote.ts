export const quote = () => import("./shipping").then(({ cost }) => cost(1));
