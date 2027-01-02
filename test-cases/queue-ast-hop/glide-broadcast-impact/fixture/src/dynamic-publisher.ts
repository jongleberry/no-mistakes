import { events } from "./events-broadcast";

declare const subject: string;

export const publishDynamic = () => events.publish(subject, {});
