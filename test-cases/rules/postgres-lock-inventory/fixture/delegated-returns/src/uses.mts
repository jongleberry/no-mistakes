import { query, sql } from "@example/db";
import { filtered } from "./filtered.mts";
import defaultLock, { ACTIVE_LOCKED, localWrap } from "./frag.mts";
import { ACTIVE_LOCKED as barrelLock } from "./barrel.mts";
import * as fragments from "./frag.mts";
import { wrap } from "./wrap.mts";
import { mixed, nested } from "./mixed.mts";
import { DEFAULT_ID, either, scalar } from "./scalars.mts";
import { pick as remoteCall } from "./remote-call.mts";
import { pick as remoteArrow } from "./remote-arrow.mts";
import { pick as remoteAlias } from "./remote-alias.mts";
import { pick as localCall } from "./local-call.mts";
import { pick as localArrow } from "./local-arrow.mts";
import { pick as localAlias } from "./local-alias.mts";
import { pick as renamedCall } from "./renamed-call.mts";
import { pick as renamedArrow } from "./renamed-arrow.mts";
import { pick as renamedAlias } from "./renamed-alias.mts";
import { pick as barrelCall } from "./barrel-call.mts";
import { pick as barrelArrow } from "./barrel-arrow.mts";
import { pick as barrelAlias } from "./barrel-alias.mts";
import { pick as defaultCall } from "./default-call.mts";
import { pick as defaultArrow } from "./default-arrow.mts";
import { pick as defaultAlias } from "./default-alias.mts";
import { pick as namespaceCall } from "./namespace-call.mts";
import { pick as namespaceArrow } from "./namespace-arrow.mts";
import { pick as namespaceAlias } from "./namespace-alias.mts";

function here({ filter }) {
  return sql`SELECT id FROM members WHERE a = ${filter}`;
}

function byId(id, n) {
  return sql`SELECT id FROM members WHERE id = ${id} LIMIT ${n}`;
}

declare const page: number;

query(filtered({ filter: remoteCall() })); // GAP
query(filtered({ filter: remoteArrow() })); // GAP
query(filtered({ filter: remoteAlias() })); // GAP
query(filtered({ filter: localCall() })); // GAP
query(filtered({ filter: localArrow() })); // GAP
query(filtered({ filter: localAlias() })); // GAP
query(filtered({ filter: renamedCall() })); // GAP
query(filtered({ filter: renamedArrow() })); // GAP
query(filtered({ filter: renamedAlias() })); // GAP
query(filtered({ filter: barrelCall() })); // GAP
query(filtered({ filter: barrelArrow() })); // GAP
query(filtered({ filter: barrelAlias() })); // GAP
query(filtered({ filter: defaultCall() })); // GAP
query(filtered({ filter: defaultArrow() })); // GAP
query(filtered({ filter: defaultAlias() })); // GAP
query(filtered({ filter: namespaceCall() })); // GAP
query(filtered({ filter: namespaceArrow() })); // GAP
query(filtered({ filter: namespaceAlias() })); // GAP
query(filtered({ filter: wrap(ACTIVE_LOCKED) })); // GAP
query(filtered({ filter: localWrap(ACTIVE_LOCKED) })); // GAP
query(filtered({ filter: wrap(defaultLock) })); // GAP
query(filtered({ filter: wrap(barrelLock) })); // GAP
query(filtered({ filter: wrap(fragments.ACTIVE_LOCKED) })); // GAP
query(filtered({ filter: wrap(remoteCall()) })); // GAP
query(filtered({ filter: mixed(false) })); // GAP
query(filtered({ filter: nested(false) })); // GAP

query(here({ filter: remoteCall() })); // GAP
query(here({ filter: remoteArrow() })); // GAP
query(here({ filter: remoteAlias() })); // GAP
query(here({ filter: localCall() })); // GAP
query(here({ filter: localArrow() })); // GAP
query(here({ filter: localAlias() })); // GAP
query(here({ filter: renamedCall() })); // GAP
query(here({ filter: renamedArrow() })); // GAP
query(here({ filter: renamedAlias() })); // GAP
query(here({ filter: barrelCall() })); // GAP
query(here({ filter: barrelArrow() })); // GAP
query(here({ filter: barrelAlias() })); // GAP
query(here({ filter: defaultCall() })); // GAP
query(here({ filter: defaultArrow() })); // GAP
query(here({ filter: defaultAlias() })); // GAP
query(here({ filter: namespaceCall() })); // GAP
query(here({ filter: namespaceArrow() })); // GAP
query(here({ filter: namespaceAlias() })); // GAP
query(here({ filter: wrap(ACTIVE_LOCKED) })); // GAP
query(here({ filter: localWrap(ACTIVE_LOCKED) })); // GAP
query(here({ filter: wrap(defaultLock) })); // GAP
query(here({ filter: wrap(barrelLock) })); // GAP
query(here({ filter: wrap(fragments.ACTIVE_LOCKED) })); // GAP
query(here({ filter: wrap(remoteCall()) })); // GAP
query(here({ filter: mixed(false) })); // GAP
query(here({ filter: nested(false) })); // GAP

query(filtered({ filter: scalar() }));
query(filtered({ filter: either(true) }));
query(filtered({ filter: DEFAULT_ID }));
query(here({ filter: scalar() }));
query(here({ filter: either(true) }));
query(here({ filter: DEFAULT_ID }));
query(byId(DEFAULT_ID, page - 1));
