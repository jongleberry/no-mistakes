import { cache } from "react";
import { serverApi as client } from "./client";

export const getCatalog = cache(async () => client.get<string>("/api/catalog?sort=title"));
