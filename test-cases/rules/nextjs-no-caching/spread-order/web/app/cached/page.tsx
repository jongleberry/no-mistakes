// Every fetch here resolves to cached behavior after write-order evaluation.
declare const unknownInit: RequestInit;
declare const unknownNext: NonNullable<RequestInit['next']>;

const cachedInit = { cache: 'force-cache' };
const typedCachedInit = { cache: 'force-cache' } as const;
const cachedInitFull = { cache: 'no-store', ...cachedInit } satisfies RequestInit;
const revalidateSpread = { revalidate: 60 };
const typedRevalidateSpread = { revalidate: false } as const;
const tagsSpread = { tags: ['tag'] };
const typedTagsSpread = { tags: ['tag'] as const };

export default async function Cached() {
  await fetch('/a', { cache: 'no-store', ...{ cache: 'force-cache' } });
  await fetch('/b', { cache: 'no-store', ...({ cache: 'force-cache' } as const) } satisfies RequestInit);
  await fetch('/c', { cache: 'no-store', cache: 'force-cache' });
  await fetch('/d', { cache: 'no-store', ...cachedInit });
  await fetch('/d-typed', { cache: 'no-store', ...typedCachedInit });
  await fetch('/e', cachedInitFull);
  await fetch('/f', { next: { revalidate: 0, ...{ revalidate: 60 } } });
  await fetch('/f-bool', { next: { revalidate: 0, ...{ revalidate: false } } });
  await fetch('/f-typed', { next: { revalidate: 0, ...typedRevalidateSpread } as const });
  await fetch('/f-const', { next: { revalidate: 0, ...revalidateSpread } });
  await fetch('/f-replace', { next: { revalidate: 0 }, ...{ next: { revalidate: 60 } } });
  await fetch('/g', { next: { ...{ tags: ['tag'] } } });
  await fetch('/g-typed', { next: { ...typedTagsSpread } });
  await fetch('/g-const', { next: { ...tagsSpread } });
  await fetch('/h', { next: { revalidate: 60, tags: ['keep'], ...{ revalidate: 0 } } });
  await fetch('/i-before', { ...unknownInit, cache: 'force-cache' });
  await fetch('/i-middle', { cache: 'no-store', ...unknownInit, cache: 'force-cache' });
  await fetch('/i-next-rev', { next: { ...unknownNext, revalidate: 60 } });
  await fetch('/i-next-tags', { next: { ...unknownNext, tags: ['after'] } });
  return null;
}
