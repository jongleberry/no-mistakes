import { client } from "@stores/cache";
export const readKey = () => client.get("key");
