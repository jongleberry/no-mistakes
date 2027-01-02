declare const app: { route: (path: string) => { get: (fn: () => void) => void } };
declare function handler(): void;

app.route("/article/:id.md").get(handler);
