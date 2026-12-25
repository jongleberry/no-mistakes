function defineRoutes<T extends object>(routes: T): T {
  return routes;
}
const defineLabels = <const T,>(_owner: string, labels: T) => Object.freeze(labels);
export const defineEntry = (entry: { slug: string }) => {
  return entry as Readonly<typeof entry>;
};

export const ROUTES = defineRoutes({ open: 1, closed: 2, archived: 3 });
export const LABELS = defineLabels("ui", ["open", "closed", "archived"] as const);
export const DEFINED_ENTRIES = [
  defineEntry({ slug: "open" }),
  defineEntry({ slug: "closed" }),
  defineEntry(Object.freeze({ slug: "archived" })),
];
