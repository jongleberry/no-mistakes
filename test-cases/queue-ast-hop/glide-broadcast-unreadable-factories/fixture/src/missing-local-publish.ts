import { missingLocalBroadcast } from "./missing-local-broadcast";

export const publishMissingLocal = () => missingLocalBroadcast.publish("broadcast.only", {});
