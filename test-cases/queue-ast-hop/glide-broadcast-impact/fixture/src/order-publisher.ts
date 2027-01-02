import { events } from "./events-broadcast";

export const publishOrder = () => events.publish("orders.created", {});
