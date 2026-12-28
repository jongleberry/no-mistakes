import { build } from "external-config";

export const options = build({ retries: 0 });

export const changed = { retries: 5 };
changed.retries = 0;
