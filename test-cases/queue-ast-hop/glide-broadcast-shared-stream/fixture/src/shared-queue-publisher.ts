import { sharedQueue } from "./shared-streams";

await sharedQueue.add("shared.job", { id: 1 });
