import { events } from "./events-broadcast";

export const publishAudit = () => events.publish("audit.created.deep", {});
