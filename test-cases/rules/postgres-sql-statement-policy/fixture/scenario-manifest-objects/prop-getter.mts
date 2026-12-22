const SHARDS = {
  get feeds() {
    return ["feed-topic"];
  },
};
export const SCENARIO_MANIFEST = Object.values(SHARDS).flat();
