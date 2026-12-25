export const ASSERTED_WRITTEN = { save: "asserted-written", other: "asserted-other" };
(<Record<string, string>>ASSERTED_WRITTEN).save = "other";

export const ASSERTED_KEPT = { save: "asserted-kept" };
export const seen = (<Record<string, string>>ASSERTED_KEPT).save;
