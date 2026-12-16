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
async function appendThrowCatchContinuesLoop(modes) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  for (const mode of modes) {
    try {
      if (mode === "preview") {
        page.rows.push({ summary: true });
        throw new Error("preview");
      }
      return { hasNext: page.rows.length === 25 };
    } catch {
      continue;
    }
  }
  return { hasNext: false };
}
async function appendThrowCatchBreaksSwitch(preview, recover) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  switch (preview) {
    case true:
      try {
        page.rows.push({ summary: true });
        throw new Error("preview");
      } catch (error) {
        if (recover) break;
        throw error;
      }
  }
  return { hasNext: page.rows.length === 25 };
}
async function appendReturnFinallyBreaksSwitch(preview, recover) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  switch (preview) {
    case true:
      try {
        page.rows.push({ summary: true });
        return { hasNext: false };
      } finally {
        if (recover) break;
      }
  }
  return { hasNext: page.rows.length === 25 };
}
