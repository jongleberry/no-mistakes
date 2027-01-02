import { events } from "./events-broadcast";

export const publishInventory = () => events.publish("inventory.updated", {});
