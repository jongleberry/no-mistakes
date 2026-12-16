async function tryCapFinally() {
  const page = await read({ limit: 25 });
  try {
    page.rows = page.rows.slice(0, 20);
  } finally {
  }
  return { hasNext: page.rows.length === 25 };
}
async function tryCapCatch() {
  const page = await read({ limit: 25 });
  try {
    page.rows = page.rows.slice(0, 20);
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function tryConditionalCap(narrow) {
  const page = await read({ limit: 25 });
  try {
    if (narrow) {
      page.rows = page.rows.slice(0, 20);
    }
  } finally {
  }
  return { hasNext: page.rows.length === 25 };
}
async function tryCapAppendFinally() {
  const page = await read({ limit: 25 });
  try {
    page.rows = page.rows.slice(0, 24);
  } finally {
    page.rows.push({ summary: true });
  }
  return { hasNext: page.rows.length === 25 };
}
