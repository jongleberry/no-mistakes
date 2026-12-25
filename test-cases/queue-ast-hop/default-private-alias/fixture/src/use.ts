import rider from "./rider-alias";
import order from "./order-alias";

const r = rider;
const o = order;

export const assign = () => r.add("assign", {});
export const place = () => o.add("place", {});
