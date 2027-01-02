declare const app: { route: (path: string) => { get: (fn: () => void) => void } };
declare function handler(): void;

app.route("/article/:id.md").get(handler);
app.route("/orphan/:id.md").get(handler);
app.route("/user/:id.md").get(handler);
app.route("/docs/:slug.md").get(handler);

for (const segment of ["guide", "tutorial"]) {
  app.route(`/${segment}/:id.md`).get(handler);
}
