import { starBroadcast } from "./star-broadcast";

export const publishStarMixed = () => starBroadcast.publish("broadcast.only", {});
