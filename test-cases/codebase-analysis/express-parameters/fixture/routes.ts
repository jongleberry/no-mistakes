import create from "express";

function install(label, app) {
  app.get("/catalog/items", (_req, res) => res.sendStatus(200));
  function nested(app) {
    app.get("/catalog/shadow", label);
  }
  nested(fake);
}

const fake = { get() {} };
function unrelated(app) {
  app.get("/catalog/fake", fake.get);
}
unrelated(fake);

class Store {
  start() {
    const service = create();
    install("items", service);
    this.attach(service);
    return service;
  }
  attach(app) {
    app.route("/catalog/orders").get((_req, res) => res.sendStatus(200));
  }
}

class Other {
  attach(app) {
    app.get("/catalog/other", fake.get);
  }
}

export const api = new Store().start();

function replace(app) {
  app = fake;
  app.get("/catalog/reassigned", fake.get);
}
replace(create());

function impostor(app) {
  app.get("/catalog/impostor", fake.get);
}
function pretend(create) {
  impostor(create());
}
pretend(() => fake);
