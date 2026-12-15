const CAP = 100;

export async function overwrittenFlag(input, enabled) {
  var enabled = false;
  const rows = [...input];
  for (let i = 0; i < rows.length; i += CAP) {
    const chunk = rows.slice(i, i + CAP);
    await read(chunk.map(row => row.active && enabled ? 'yes' : 'no'));
  }
}

export async function unchangedFlag(input, enabled) {
  var enabled;
  const rows = [...input];
  for (let i = 0; i < rows.length; i += CAP) {
    const chunk = rows.slice(i, i + CAP);
    await read(chunk.map(row => row.active && enabled ? 'yes' : 'no'));
  }
}
