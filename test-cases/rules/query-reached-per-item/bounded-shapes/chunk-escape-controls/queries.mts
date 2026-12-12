import { readRows } from './rows.mjs';
import { enqueueParcel } from './queue.mjs';

const CAP = 100;
function replaceSlice(ids: string[]) {
  ids.slice = start => [ids[start ?? 0]];
}

export async function selected(ids: string[], backup: string[], key: 'primary' | 'backup') {
  const alias = ids;
  for (let i = 0; i < ids.length; i += CAP) {
    replaceSlice(({ primary: alias, backup })[key]);
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function elements(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    console.log(...ids, [...ids]);
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function nested(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    replaceSlice(...[ids] as const);
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function shadow(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const batch = ids.slice(i, i + CAP);
    await readRows(batch.map(ids => String(ids)));
  }
}

export async function capture(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const batch = ids.slice(i, i + CAP);
    await readRows(batch.map(id => (replaceSlice(ids), id)));
    await readRows(ids.slice(i, i + CAP));
    await enqueueParcel(batch);
  }
}

export async function mapped(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    await readRows(ids.slice(i, i + CAP).map(id => JSON.stringify(id)));
  }
}

export async function reads(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    ids.includes('sample');
    ids.join();
    ids[i].trim();
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function conditional(ids: string[], backup: string[], flag: boolean) {
  const alias = ids;
  for (let i = 0; i < ids.length; i += CAP) {
    replaceSlice((flag ? [alias] : [backup])[0]);
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function deep(ids: string[]) {
  const alias = ids;
  for (let i = 0; i < ids.length; i += CAP) {
    replaceSlice([[alias]][0][0]);
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function element(ids: string[], backup: string[], flag: boolean) {
  for (let i = 0; i < ids.length; i += CAP) {
    console.log((flag ? ids : backup)[0]);
    await readRows(ids.slice(i, i + CAP));
  }
}

type Limits = { batch: { limit: number } };

function setLimit(batch: Limits['batch'], limit: number) {
  batch.limit = limit;
}

export async function resize(ids: string[], options: Limits, defaults: Limits, flag: boolean) {
  for (let i = 0; i < ids.length; i += Math.min(options.batch.limit, 100)) {
    setLimit((flag ? options : defaults).batch, 1);
    await readRows(ids.slice(i, i + Math.min(options.batch.limit, 100)));
    setLimit((flag ? options : defaults).batch, 2);
  }
}

export async function stable(ids: string[], options: Limits) {
  for (let i = 0; i < ids.length; i += Math.min(options.batch.limit, 100)) {
    console.log(options.batch['limit'], options['batch'].limit);
    await readRows(ids.slice(i, i + Math.min(options.batch.limit, 100)));
  }
}

export async function shadowPath(ids: { batch: string }[], options: Limits) {
  for (let i = 0; i < ids.length; i += Math.min(options.batch.limit, 100)) {
    const batch = ids.slice(i, i + Math.min(options.batch.limit, 100));
    await readRows(batch.map(options => String(options.batch)));
    await readRows(batch.map(options => String(options['batch'])));
  }
}

type Changing = { batch: { limit: number; includes(): void; indexOf(): void } };

export async function customMethods(ids: string[], options: Changing) {
  for (let i = 0; i < ids.length; i += Math.min(options.batch.limit, 100)) {
    options.batch.includes();
    await readRows(ids.slice(i, i + Math.min(options.batch.limit, 100)));
    options.batch.indexOf();
  }
}

export async function aliasReads(ids: string[]) {
  const alias = ids;
  for (let i = 0; i < ids.length; i += CAP) {
    alias.includes('sample');
    alias['join']();
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function localReads(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const alias = ids;
    const [first] = ids;
    alias.includes(first);
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function localEscape(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const alias = ids;
    const next = alias;
    replaceSlice(next);
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function predicates(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    ids.some(id => id.length > 0);
    ids.filter(id => id.trim());
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function exposedCallback(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    ids.some((id, index, source) => {
      replaceSlice(source);
      return id === source[index];
    });
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function storedAlias(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const alias = ids;
    const holder = { alias };
    replaceSlice(holder.alias);
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function optionalRows(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    await readRows(ids.slice(i, i + CAP).map(id => id || undefined));
  }
}

export async function shadowedFallback(ids: string[], undefined: string) {
  for (let i = 0; i < ids.length; i += CAP) {
    await readRows(ids.slice(i, i + CAP).map(id => id || undefined));
  }
}

export async function scalarMetadata(ids: string[], original: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const metadata = { sameInput: ids === original };
    console.log(metadata);
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function dynamicLimit(ids: string[], options: Limits, key: keyof Limits) {
  for (let i = 0; i < ids.length; i += Math.min(options.batch.limit, 100)) {
    setLimit(options[key], 1);
    await readRows(ids.slice(i, i + Math.min(options.batch.limit, 100)));
  }
}

function resizeCopy(options: Limits) {
  options.batch.limit = 1;
}

export async function copiedLimit(ids: string[], options: Limits) {
  for (let i = 0; i < ids.length; i += Math.min(options.batch.limit, 100)) {
    resizeCopy({ ...options });
    await readRows(ids.slice(i, i + Math.min(options.batch.limit, 100)));
  }
}

export async function loggedLimit(ids: string[], options: Limits, key: keyof Limits) {
  for (let i = 0; i < ids.length; i += Math.min(options.batch.limit, 100)) {
    console.log(options[key].limit, options[key]['limit']);
    await readRows(ids.slice(i, i + Math.min(options.batch.limit, 100)));
  }
}

type Profiles = { active: Limits; backup: Limits };

export async function nestedLimit(ids: string[], profiles: Profiles, key: keyof Profiles) {
  for (let i = 0; i < ids.length; i += Math.min(profiles.active.batch.limit, 100)) {
    setLimit(profiles[key].batch, 1);
    await readRows(ids.slice(i, i + Math.min(profiles.active.batch.limit, 100)));
  }
}

type NamedProfiles = { 'api.example': Limits; api: { example: Limits } };

export async function dottedLimit(ids: string[], profiles: NamedProfiles, key: 'api.example') {
  for (let i = 0; i < ids.length; i += Math.min(profiles['api.example'].batch.limit, 100)) {
    setLimit(profiles[key].batch, 1);
    await readRows(ids.slice(i, i + Math.min(profiles['api.example'].batch.limit, 100)));
  }
}

export async function separatePath(ids: string[], profiles: NamedProfiles) {
  for (let i = 0; i < ids.length; i += Math.min(profiles['api.example'].batch.limit, 100)) {
    setLimit(profiles.api.example.batch, 1);
    await readRows(ids.slice(i, i + Math.min(profiles['api.example'].batch.limit, 100)));
  }
}
