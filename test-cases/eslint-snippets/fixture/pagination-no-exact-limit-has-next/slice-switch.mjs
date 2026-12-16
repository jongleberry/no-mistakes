async function switchCapSameCase(kind) {
  const page = await read({ limit: 25 });
  switch (kind) {
    case "cap":
      page.rows = page.rows.slice(0, 20);
      return { hasNext: page.rows.length === 25 };
    default:
      return { hasNext: false };
  }
}
async function switchCapDifferentCase(kind) {
  const page = await read({ limit: 25 });
  switch (kind) {
    case "cap":
      page.rows = page.rows.slice(0, 20);
    case "check":
      return { hasNext: page.rows.length === 25 };
    default:
      return { hasNext: false };
  }
}
async function switchConditionalCap(kind, narrow) {
  const page = await read({ limit: 25 });
  switch (kind) {
    case "cap":
      if (narrow) {
        page.rows = page.rows.slice(0, 20);
      }
      return { hasNext: page.rows.length === 25 };
    default:
      return { hasNext: false };
  }
}
async function switchCapAppendSameCase(kind) {
  const page = await read({ limit: 25 });
  switch (kind) {
    case "cap":
      page.rows = page.rows.slice(0, 24);
      page.rows.push({ summary: true });
      return { hasNext: page.rows.length === 25 };
    default:
      return { hasNext: false };
  }
}
