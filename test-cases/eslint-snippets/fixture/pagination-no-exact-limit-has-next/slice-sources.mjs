async function largerCapAfterExactFetch() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 30);
  return { hasNext: page.rows.length === 25 };
}
async function foreignSliceCopy(replacement) {
  const page = await read({ limit: 25 });
  page.rows = replacement.slice(0);
  return { hasNext: page.rows.length === 25 };
}
async function foreignSliceTrim(replacement) {
  const page = await read({ limit: 25 });
  page.rows = replacement.slice(-25);
  return { hasNext: page.rows.length === 25 };
}
async function foreignSliceRange(replacement) {
  const page = await read({ limit: 25 });
  page.rows = replacement.slice(0, 25);
  return { hasNext: page.rows.length === 25 };
}
async function smallerCapAfterExactFetch() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 10);
  return { hasNext: page.rows.length === 25 };
}
async function sameSourceTrim() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 25);
  return { hasNext: page.rows.length === 25 };
}
async function successiveSlicesTightestCap() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 10);
  page.rows = page.rows.slice(0, 30);
  return { hasNext: page.rows.length === 25 };
}
async function successiveLargerCaps() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 30);
  page.rows = page.rows.slice(0, 40);
  return { hasNext: page.rows.length === 25 };
}
async function conditionalSmallerCap(narrow) {
  const page = await read({ limit: 25 });
  if (narrow) {
    page.rows = page.rows.slice(0, 10);
  }
  page.rows = page.rows.slice(0, 30);
  return { hasNext: page.rows.length === 25 };
}
async function smallerCapBeforeHoistedHelper() {
  const page = await read({ limit: 25 });
  const early = check();
  page.rows = page.rows.slice(0, 10);
  function check() {
    return { hasNext: page.rows.length === 25 };
  }
  return early;
}
async function smallerCapThenAppend() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 10);
  page.rows.push({ summary: true });
  return { hasNext: page.rows.length === 25 };
}
async function largerCapThenAppend() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  page.rows.push({ summary: true });
  return { hasNext: page.rows.length === 25 };
}
async function capThenSplice() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  page.rows.splice(page.rows.length, 0, { summary: true });
  return { hasNext: page.rows.length === 25 };
}
async function capThenRemovingSplice() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 10);
  page.rows.splice(0, 1);
  return { hasNext: page.rows.length === 25 };
}
async function capThenSpreadAppend(extra) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 10);
  page.rows.push(...extra);
  return { hasNext: page.rows.length === 25 };
}
async function appendBranchReturns(preview) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  if (preview) {
    page.rows.push({ summary: true });
    return { hasNext: false };
  }
  return { hasNext: page.rows.length === 25 };
}
async function appendBranchFallsThrough(preview) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  if (preview) {
    page.rows.push({ summary: true });
  }
  return { hasNext: page.rows.length === 25 };
}
async function capThenLoopAppend(items) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 10);
  for (const item of items) {
    page.rows.push(item);
  }
  return { hasNext: page.rows.length === 25 };
}
async function capThenClosureAppend() {
  const page = await read({ limit: 25 });
  const append = () => {
    page.rows.push({ summary: true });
  };
  page.rows = page.rows.slice(0, 10);
  append();
  return { hasNext: page.rows.length === 25 };
}
async function removingSpliceLoop(items) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 10);
  for (const item of items) {
    page.rows.splice(0, 1);
  }
  return { hasNext: page.rows.length === 25 };
}
async function removingSpliceClosure() {
  const page = await read({ limit: 25 });
  const remove = () => {
    page.rows.splice(0, 1);
  };
  page.rows = page.rows.slice(0, 10);
  remove();
  return { hasNext: page.rows.length === 25 };
}
async function capThenParenthesizedOptionalPush() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  (page.rows?.push)({ summary: true });
  return { hasNext: page.rows.length === 25 };
}
async function capThenParenthesizedOptionalPushSmallCap() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 10);
  (page.rows?.push)({ summary: true });
  return { hasNext: page.rows.length === 25 };
}
async function loopMutationBeforeOuterReturn(items) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    for (const item of items) page.rows.push(item);
    return { hasNext: false };
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function laterLoopMutationReadsNextIteration() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  for (let index = 0; index < 2; index++) {
    const hasNext = page.rows.length === 25;
    page.rows.push({ summary: true });
    consume(hasNext);
  }
  return { hasNext: false };
}
async function laterLoopMutationAfterComparison() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  const hasNext = page.rows.length === 25;
  for (let index = 0; index < 2; index++) {
    page.rows.push({ summary: true });
  }
  return { hasNext };
}
async function loopSliceReappliedPushBefore(items) {
  const page = await read({ limit: 25 });
  while (items.length > 0) {
    page.rows.push(items.shift());
    page.rows = page.rows.slice(0, 24);
    const hasNext = page.rows.length === 25;
    consume(hasNext);
  }
  return { hasNext: false };
}
async function loopSliceReappliedPushAfter(items) {
  const page = await read({ limit: 25 });
  while (items.length > 0) {
    page.rows = page.rows.slice(0, 24);
    const hasNext = page.rows.length === 25;
    consume(hasNext);
    page.rows.push(items.shift());
  }
  return { hasNext: false };
}
async function innerLoopComparisonCanRepeatWithoutSlice(items) {
  const page = await read({ limit: 25 });
  while (items.length > 0) {
    page.rows = page.rows.slice(0, 24);
    for (const item of items) {
      const hasNext = page.rows.length === 25;
      consume(hasNext);
      page.rows.push(item);
    }
  }
  return { hasNext: false };
}
async function unbracedLoopReturnsWithoutHandler(extras, preview) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  if (preview) {
    for (const item of extras) page.rows.push(item);
    return { hasNext: false };
  }
  return { hasNext: page.rows.length === 25 };
}
