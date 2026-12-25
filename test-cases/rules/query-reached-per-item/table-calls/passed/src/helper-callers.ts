import * as helpers from "./helpers";
import { load, trim } from "./load";

declare function rows(): Promise<{ save(): Promise<void> }[]>;

export async function reaching(ids: string[], kind: string) {
  await helpers.byKey(ids, { trim, load }, kind); // finding
  await helpers.orOwn(ids, kind, { load }); // finding
  await helpers.withDefault(ids, kind); // finding
  await helpers.rest(trim, load); // finding
  await helpers.rest(...[trim, load]); // finding
  await helpers.copied([load]); // finding
  await helpers.values({ load }); // finding
  await helpers.merged(ids, { load }, kind); // finding
  await helpers.destructured({ tasks: [load] }); // finding
  await helpers.options({ tasks: [load] }); // finding
  await helpers.hooks([{ trim }, { load }], kind); // finding
  await helpers.named({ first: { load } }, kind); // finding
  await helpers.member(ids, load, "run"); // finding
  await helpers.entries([load]);
  await helpers.pair({ load }, kind);
  await helpers.byStore(ids, { user: { load } }, kind); // finding
}

export async function clean(ids: string[], kind: string) {
  await helpers.byKey(ids, { trim }, kind);
  await helpers.orOwn(ids, kind);
  await helpers.withDefault(ids, kind, { trim });
  await helpers.rest(trim, trim);
  await helpers.rest(...[trim]);
  await helpers.copied([trim]);
  await helpers.values({ trim });
  await helpers.merged(ids, { trim }, kind);
  await helpers.destructured({ tasks: [trim] });
  await helpers.options({ tasks: [trim] });
  await helpers.others({ trim }, ids, kind);
  await helpers.hooks([{ trim }], kind);
  await helpers.named({ first: { trim } }, kind);
  await helpers.member(ids, trim, "run");
  await helpers.byStore(ids, { user: { load: trim } }, kind);
  await helpers.saveAll(await rows());
  await helpers.nested({ run: [trim], children: [{ run: [trim], children: [] }] }, 0);
}
