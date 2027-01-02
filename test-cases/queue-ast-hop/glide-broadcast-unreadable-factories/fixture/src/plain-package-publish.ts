import { plainPackageBroadcast } from "./plain-package-broadcast";

export const publishPlainPackage = () => plainPackageBroadcast.publish("broadcast.only", {});
