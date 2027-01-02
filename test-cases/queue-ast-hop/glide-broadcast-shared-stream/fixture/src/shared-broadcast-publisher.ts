import { sharedBroadcast } from "./shared-streams";

await sharedBroadcast.publish("shared.event", { id: 2 });
