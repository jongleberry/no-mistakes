import { cache } from "react";
import { serverApi as client } from "./client";

export const getIgnored = cache(async () => client.get<string>("/api/ignored"));
