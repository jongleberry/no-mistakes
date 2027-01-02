import { otherEvents } from "./other-broadcast";

export const publishOtherUnmatched = () => otherEvents.publish("inventory.updated", {});
