const groups = [{ name: "search", scales: ["small", "large"] }] as const;

export const FIELD_IDS = groups.flatMap((group) =>
  group.scales.map((scale) => `${group.name}-${scale}`),
);
