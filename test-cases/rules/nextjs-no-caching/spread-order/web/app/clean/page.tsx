// Every fetch here resolves to uncached behavior after write-order evaluation.
declare const unknownInit: RequestInit;
declare const unknownNext: NonNullable<RequestInit['next']>;

const cleanInit = { cache: 'no-store' };
const typedCleanInit = { cache: 'no-store' } as const;
const cleanInitFull = { cache: 'force-cache', ...cleanInit } satisfies RequestInit;
const zeroRevalidateSpread = { revalidate: 0 };
const typedZeroRevalidateSpread = { revalidate: 0 } as const;
const clearTagsSpread = { tags: undefined };
const safeAfterUnknown = { ...unknownInit, cache: 'no-store' };

export default async function Clean() {
  await fetch('/a', { cache: 'force-cache', ...{ cache: 'no-store' } });
  await fetch('/b', { cache: 'force-cache', ...({ cache: 'no-store' } as const) } satisfies RequestInit);
  await fetch('/c', { cache: 'force-cache', cache: 'no-store' });
  await fetch('/d', { cache: 'force-cache', ...cleanInit });
  await fetch('/d-typed', { cache: 'force-cache', ...typedCleanInit });
  await fetch('/e', cleanInitFull);
  await fetch('/f', { next: { revalidate: 60, ...{ revalidate: 0 } } });
  await fetch('/f-bool', { next: { revalidate: false, ...{ revalidate: 0 } } });
  await fetch('/f-typed', { next: { revalidate: 60, ...typedZeroRevalidateSpread } as const });
  await fetch('/f-const', { next: { revalidate: 60, ...zeroRevalidateSpread } });
  await fetch('/g', { next: { tags: ['tag'], ...{ tags: undefined } } });
  await fetch('/g-const', { next: { tags: ['tag'], ...clearTagsSpread } });
  await fetch('/h-replace', { next: { revalidate: 60, tags: ['a'] }, ...{ next: { revalidate: 0 } } });
  await fetch('/h-undef', { next: { revalidate: 60 }, ...{ next: undefined } });
  await fetch('/i-before', { ...unknownInit, cache: 'no-store' });
  await fetch('/i-middle', { cache: 'force-cache', ...unknownInit, cache: 'no-store' });
  await fetch('/i-next-rev', { next: { ...unknownNext, revalidate: 0 } });
  await fetch('/i-next-rev-mid', { next: { revalidate: 60, ...unknownNext, revalidate: 0 } });
  await fetch('/i-next-replace', { next: { revalidate: 60, tags: ['a'] }, ...unknownInit, next: { revalidate: 0 } });
  await fetch('/j', { cache: 'force-cache', ...safeAfterUnknown });
  await fetch('/k', { cache: 'no-store', ...{ headers: { 'x-test': '1' } } });
  return null;
}
