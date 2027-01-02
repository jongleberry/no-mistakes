import { otherEvents } from "./other-broadcast";

export const publishOtherOrder = () => otherEvents.publish("orders.placed", {});
