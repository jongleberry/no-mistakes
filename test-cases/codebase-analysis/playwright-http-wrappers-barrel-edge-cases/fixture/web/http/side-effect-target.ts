import { serverApi } from "./client";

export type Session = { id: string };
export const boot = () => serverApi.get("/v1/boot");
void boot();
