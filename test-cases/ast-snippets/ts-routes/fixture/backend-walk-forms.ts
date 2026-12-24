const app = express();

if (ready) {
  app.get("/if", handler);
}
try {
  app.get("/try", handler);
} catch {
  app.get("/catch", handler);
} finally {
  app.get("/finally", handler);
}
switch (kind) {
  case "a":
    app.get("/switch", handler);
}
for (const item of items) app.get("/for-of", handler);
while (ready) app.get("/while", handler);
do app.get("/do", handler);
while (ready);

class Server {
  routes = () => app.get("/class-field", handler);
  start() {
    app.get("/class-method", handler);
  }
}

listen(() => {
  app.get("/callback-argument", handler);
});

export const register = () => {
  app.get("/exported-arrow", handler);
  return app.get("/return", handler);
};

export default function () {
  app.get("/default-function", handler);
}

async function later() {
  await app.get("/await", handler);
  return new Promise(() => app?.get("/new-promise", handler));
}

app.get("*", handler);
app.options("/bare");
app.get("env", handler);

// Reading a setting is not a registration.
if (app.get("env") === "development") {
  log(app.get(`views`));
}

const PATH = "/api/const";
export function serve() {
  return () => Bun.serve({ routes: { [PATH]: ok } });
}
