declare function loadIds(): string[];
export const SCENARIO_MANIFEST = Object.values({ ok: ["feed-topic"], bad: loadIds() }).flat();
