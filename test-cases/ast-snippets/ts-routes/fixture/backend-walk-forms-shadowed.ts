try {
  run();
} catch (app) {
  app.get("/ignored-catch", handler);
}
for (const app of apps) app.get("/ignored-for-of", handler);
for (const app in apps) app.get("/ignored-for-in", handler);
for (let app = first; app; ) {
  app.get("/ignored-for", handler);
}
listen(function app() {
  app.get("/ignored-function-name", handler);
});
export const Named = class app {
  start() {
    app.get("/ignored-class-name", handler);
  }
};
switch (kind) {
  case "a":
    const app = fake;
    break;
  case "b":
    app.get("/ignored-switch", handler);
}
class StaticBlock {
  static {
    const app = fake;
    app.get("/ignored-static-block", handler);
  }
}
namespace Inner {
  const app = fake;
  app.get("/ignored-namespace", handler);
}
export default function register(app) {
  app.get("/ignored-parameter", handler);
}
listen((app) => app.get("/ignored-arrow-parameter", handler));
listen(() => {
  const app = fake;
  app.get("/ignored-arrow-local", handler);
});

app.get("/after-scopes", handler);
