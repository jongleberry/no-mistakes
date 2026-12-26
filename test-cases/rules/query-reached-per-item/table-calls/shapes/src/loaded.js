const createApp = require("@example/server");
const { createLogger, Router } = require("@example/log");
const { read } = require("@example/db");
const db = require("@example/db");
const save = require("@example/kit").tools.save;
const { format } = require("@example/text");
const { appRoutes, childLog } = require("./services");
const nsTables = require("./ns-tables");
const local = require("./local");

nsTables.cjsLoaders.item = (id) => read(id);

const app = createApp();
const log = createLogger({ name: "items" });
const router = new Router();
const child = createApp.router({ deep: true }).child();
const direct = require("@example/log")();
const clean = { item: format, whole: require("@example/text") };
const stages = { app, log };

const named = { item: read };
const member = { item: db.read };
const nested = { item: save };
const inline = { item: require("@example/db").read };
const given = createApp({ item: read });
const wrapper = { item: (id) => read(id) };
const localFunction = { item: local.fetchOne };

exports.packageObjects = function packageObjects(ids, kind) {
  const inner = require("@example/log").createLogger();
  for (const id of ids) {
    app[kind](id);
    log[kind](id);
    router[kind](id);
    child[kind](id);
    direct[kind](id);
    inner[kind](id);
    clean[kind](id);
    stages[kind][kind](id);
    childLog[kind](id);
    nsTables.cjsClean[kind](id);
  }
};

exports.ownFunctions = function ownFunctions(ids, kind) {
  const { read: readOne } = require("@example/db");
  const inner = { item: readOne };
  for (const id of ids) {
    named[kind](id); // reported
    member[kind](id); // reported
    nested[kind](id); // reported
    inline[kind](id); // reported
    given[kind](id); // reported
    wrapper[kind](id); // reported
    inner[kind](id); // reported
    localFunction[kind](id); // reported
    appRoutes[kind](id); // reported
    db[kind](id); // reported
    nsTables.cjsLoaders[kind](id); // reported
  }
};
