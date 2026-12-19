const SOURCES = [
  { name: 'feed', live: true },
  { name: 'archive', live: false },
] as const;
const labels: string[] = [];
SOURCES.forEach((source) => {
  const label = `${source.name}:${source.live}`;
  labels.push(label);
});
const counts = SOURCES.reduce(
  (tally, source) => {
    tally[source.name] = (tally[source.name] ?? 0) + 1;
    return tally;
  },
  {} as Record<string, number>,
);
void counts;

export const EXPLAIN_SCENARIO_IDS = SOURCES.map((source) => source.name);
