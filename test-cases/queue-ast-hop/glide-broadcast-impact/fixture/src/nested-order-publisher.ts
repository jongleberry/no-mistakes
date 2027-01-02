import { events } from "./events-broadcast";

export const publishNestedOrder = () => events.publish("orders.placed.customer", {});
