import { query, sql, raw } from "@example/db";
import dedent from "dedent";
import { v5 } from "uuid";
import { f as remoteF, g as remoteG } from "./helpers.mts";
import { barrelTag, indirect } from "./barrel.mts";
import { ACTIVE_LOCKED, DEFAULT_ID, NIL, factory, identity, locking, named } from "./values.mts";

declare const on: boolean;
declare const x: string;
declare const limit: number;

function g(filter: unknown) {
  return sql`SELECT id FROM members WHERE ${filter}`;
}

function f({ filter }: { filter: unknown }) {
  return sql`SELECT id FROM members WHERE ${filter}`;
}

function gLiteral() {
  return g("active");
}
query(g("active"));
query(gLiteral());

function gNumber() {
  return g(12);
}
query(g(12));
query(gNumber());

function gConstant() {
  return g(NIL);
}
query(g(NIL));
query(gConstant());

function gId() {
  return g(DEFAULT_ID);
}
query(g(DEFAULT_ID));
query(gId());

function gFragment() {
  return g(ACTIVE_LOCKED);
}
query(g(ACTIVE_LOCKED));
query(gFragment());

function gCall() {
  return g(locking());
}
query(g(locking()));
query(gCall());

function gFactory() {
  return g(factory());
}
query(g(factory()));
query(gFactory());

function gPass() {
  return g(identity(ACTIVE_LOCKED));
}
query(g(identity(ACTIVE_LOCKED)));
query(gPass());

function gBarrel() {
  return g(indirect("active FOR UPDATE"));
}
query(g(indirect("active FOR UPDATE")));
query(gBarrel());

function gNamed() {
  return g(named(on));
}
query(g(named(on)));
query(gNamed());

function gTag() {
  return g(raw("active FOR UPDATE"));
}
query(g(raw("active FOR UPDATE")));
query(gTag());

function gPackage() {
  return g(v5(x, x));
}
query(g(v5(x, x)));
query(gPackage());

function gMethod() {
  return g(x.trim());
}
query(g(x.trim()));
query(gMethod());

function fLiteral() {
  return f({ filter: "active" });
}
query(f({ filter: "active" }));
query(fLiteral());

function fNumber() {
  return f({ filter: 12 });
}
query(f({ filter: 12 }));
query(fNumber());

function fConstant() {
  return f({ filter: NIL });
}
query(f({ filter: NIL }));
query(fConstant());

function fId() {
  return f({ filter: DEFAULT_ID });
}
query(f({ filter: DEFAULT_ID }));
query(fId());

function fFragment() {
  return f({ filter: ACTIVE_LOCKED });
}
query(f({ filter: ACTIVE_LOCKED }));
query(fFragment());

function fCall() {
  return f({ filter: locking() });
}
query(f({ filter: locking() }));
query(fCall());

function fFactory() {
  return f({ filter: factory() });
}
query(f({ filter: factory() }));
query(fFactory());

function fPass() {
  return f({ filter: identity(ACTIVE_LOCKED) });
}
query(f({ filter: identity(ACTIVE_LOCKED) }));
query(fPass());

function fBarrel() {
  return f({ filter: indirect("active FOR UPDATE") });
}
query(f({ filter: indirect("active FOR UPDATE") }));
query(fBarrel());

function fNamed() {
  return f({ filter: named(on) });
}
query(f({ filter: named(on) }));
query(fNamed());

function fTag() {
  return f({ filter: raw("active FOR UPDATE") });
}
query(f({ filter: raw("active FOR UPDATE") }));
query(fTag());

function fPackage() {
  return f({ filter: v5(x, x) });
}
query(f({ filter: v5(x, x) }));
query(fPackage());

function fMethod() {
  return f({ filter: x.trim() });
}
query(f({ filter: x.trim() }));
query(fMethod());

function remoteGLiteral() {
  return remoteG("active");
}
query(remoteG("active"));
query(remoteGLiteral());

function remoteGNumber() {
  return remoteG(12);
}
query(remoteG(12));
query(remoteGNumber());

function remoteGConstant() {
  return remoteG(NIL);
}
query(remoteG(NIL));
query(remoteGConstant());

function remoteGId() {
  return remoteG(DEFAULT_ID);
}
query(remoteG(DEFAULT_ID));
query(remoteGId());

function remoteGFragment() {
  return remoteG(ACTIVE_LOCKED);
}
query(remoteG(ACTIVE_LOCKED));
query(remoteGFragment());

function remoteGCall() {
  return remoteG(locking());
}
query(remoteG(locking()));
query(remoteGCall());

function remoteGFactory() {
  return remoteG(factory());
}
query(remoteG(factory()));
query(remoteGFactory());

function remoteGPass() {
  return remoteG(identity(ACTIVE_LOCKED));
}
query(remoteG(identity(ACTIVE_LOCKED)));
query(remoteGPass());

function remoteGBarrel() {
  return remoteG(indirect("active FOR UPDATE"));
}
query(remoteG(indirect("active FOR UPDATE")));
query(remoteGBarrel());

function remoteGNamed() {
  return remoteG(named(on));
}
query(remoteG(named(on)));
query(remoteGNamed());

function remoteGTag() {
  return remoteG(raw("active FOR UPDATE"));
}
query(remoteG(raw("active FOR UPDATE")));
query(remoteGTag());

function remoteGPackage() {
  return remoteG(v5(x, x));
}
query(remoteG(v5(x, x)));
query(remoteGPackage());

function remoteGMethod() {
  return remoteG(x.trim());
}
query(remoteG(x.trim()));
query(remoteGMethod());

function remoteFLiteral() {
  return remoteF({ filter: "active" });
}
query(remoteF({ filter: "active" }));
query(remoteFLiteral());

function remoteFNumber() {
  return remoteF({ filter: 12 });
}
query(remoteF({ filter: 12 }));
query(remoteFNumber());

function remoteFConstant() {
  return remoteF({ filter: NIL });
}
query(remoteF({ filter: NIL }));
query(remoteFConstant());

function remoteFId() {
  return remoteF({ filter: DEFAULT_ID });
}
query(remoteF({ filter: DEFAULT_ID }));
query(remoteFId());

function remoteFFragment() {
  return remoteF({ filter: ACTIVE_LOCKED });
}
query(remoteF({ filter: ACTIVE_LOCKED }));
query(remoteFFragment());

function remoteFCall() {
  return remoteF({ filter: locking() });
}
query(remoteF({ filter: locking() }));
query(remoteFCall());

function remoteFFactory() {
  return remoteF({ filter: factory() });
}
query(remoteF({ filter: factory() }));
query(remoteFFactory());

function remoteFPass() {
  return remoteF({ filter: identity(ACTIVE_LOCKED) });
}
query(remoteF({ filter: identity(ACTIVE_LOCKED) }));
query(remoteFPass());

function remoteFBarrel() {
  return remoteF({ filter: indirect("active FOR UPDATE") });
}
query(remoteF({ filter: indirect("active FOR UPDATE") }));
query(remoteFBarrel());

function remoteFNamed() {
  return remoteF({ filter: named(on) });
}
query(remoteF({ filter: named(on) }));
query(remoteFNamed());

function remoteFTag() {
  return remoteF({ filter: raw("active FOR UPDATE") });
}
query(remoteF({ filter: raw("active FOR UPDATE") }));
query(remoteFTag());

function remoteFPackage() {
  return remoteF({ filter: v5(x, x) });
}
query(remoteF({ filter: v5(x, x) }));
query(remoteFPackage());

function remoteFMethod() {
  return remoteF({ filter: x.trim() });
}
query(remoteF({ filter: x.trim() }));
query(remoteFMethod());

function byId(id: unknown, count: number) {
  return sql`SELECT id FROM members WHERE id = ${id} LIMIT ${count}`;
}
function h({ filter, id }) {
  return sql`SELECT id FROM members WHERE ${filter} AND id = ${id}`;
}
query(byId(DEFAULT_ID, limit + 1));
query(h({ filter: locking(), id: x.trim() }));
query(f(...[{ filter: locking() }]));

function byIdParts({ id }: { id: unknown }) {
  return sql`SELECT id FROM members WHERE id = ${id}`;
}
query(byIdParts({ id: NIL }));

function gTagged() {
  return g(barrelTag`active FOR UPDATE`);
}
query(g(barrelTag`active FOR UPDATE`));
query(gTagged());

function fTagged() {
  return f({ filter: barrelTag`active FOR UPDATE` });
}
query(f({ filter: barrelTag`active FOR UPDATE` }));
query(fTagged());

function remoteGTagged() {
  return remoteG(barrelTag`active FOR UPDATE`);
}
query(remoteG(barrelTag`active FOR UPDATE`));
query(remoteGTagged());

function remoteFTagged() {
  return remoteF({ filter: barrelTag`active FOR UPDATE` });
}
query(remoteF({ filter: barrelTag`active FOR UPDATE` }));
query(remoteFTagged());
query(sql`SELECT id FROM members WHERE ${barrelTag`active FOR UPDATE`}`);

function gPackageTag() {
  return g(dedent`active FOR UPDATE`);
}
query(g(dedent`active FOR UPDATE`));
query(gPackageTag());

function fPackageTag() {
  return f({ filter: dedent`active FOR UPDATE` });
}
query(f({ filter: dedent`active FOR UPDATE` }));
query(fPackageTag());

function remoteGPackageTag() {
  return remoteG(dedent`active FOR UPDATE`);
}
query(remoteG(dedent`active FOR UPDATE`));
query(remoteGPackageTag());

function remoteFPackageTag() {
  return remoteF({ filter: dedent`active FOR UPDATE` });
}
query(remoteF({ filter: dedent`active FOR UPDATE` }));
query(remoteFPackageTag());
query(sql`SELECT id FROM members WHERE ${dedent`active FOR UPDATE`}`);
