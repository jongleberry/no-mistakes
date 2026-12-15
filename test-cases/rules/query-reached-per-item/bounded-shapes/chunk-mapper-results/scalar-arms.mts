declare function read(values: (number | bigint | string | boolean | null)[]): Promise<void>;

const CAP = 100;
type Row = { active: boolean };

export async function readLabels(rows: Row[], enabled: boolean) {
  for (let i = 0; i < rows.length; i += CAP) {
    const chunk = rows.slice(i, i + CAP);
    await read(chunk.map(row => row.active && enabled ? -1 : -1));
    await read(chunk.map(row => row.active && enabled ? -1 : -2));
    await read(chunk.map(row => row.active && enabled ? -0 : 0));
    await read(chunk.map(row => row.active && enabled ? -0n : 0n));
    await read(chunk.map(row => row.active && enabled ? -0x1n : -1n));
    await read(chunk.map(row => row.active && enabled ? -1n : 1n));
    await read(chunk.map(row => row.active && enabled ? ('same' as const) : `same`));
    await read(chunk.map(row => row.active && enabled ? `yes` : false));
    await read(chunk.map(row => row.active && enabled ? null : false));
  }
}
