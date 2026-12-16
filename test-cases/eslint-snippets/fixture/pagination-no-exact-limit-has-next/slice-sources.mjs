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
async function appendThrowCaught() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    page.rows.push({ summary: true });
    throw new Error("preview");
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function appendReturnFinally() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    page.rows.push({ summary: true });
    return { hasNext: false };
  } finally {
    page.hasNext = page.rows.length === 25;
  }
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
async function appendThrowCatchReturns(preview) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    if (preview) {
      page.rows.push({ summary: true });
      throw new Error("preview");
    }
  } catch {
    return { hasNext: false };
  }
  return { hasNext: page.rows.length === 25 };
}
async function appendThrowCheckInsideTry(preview) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    if (preview) {
      page.rows.push({ summary: true });
      throw new Error("preview");
    }
    return { hasNext: page.rows.length === 25 };
  } catch {
    return { hasNext: false };
  }
}
async function appendThrowCheckInsideCatch() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    page.rows.push({ summary: true });
    throw new Error("preview");
  } catch {
    return { hasNext: page.rows.length === 25 };
  }
}
