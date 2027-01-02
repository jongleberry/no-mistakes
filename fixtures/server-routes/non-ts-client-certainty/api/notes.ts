declare const app: { route: (path: string) => { get: (fn: () => void) => void } };
declare function handler(): void;

app.route("/api/notes/:name.md").get(handler);
