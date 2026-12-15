declare function read(values: string[]): Promise<void>;
declare function log(value: string): void;

const CAP = 100;
type Row = { id: string; active: boolean };

export async function readLabels(rows: Row[], enabled: boolean) {
  for (let i = 0; i < rows.length; i += CAP) {
    const chunk = rows.slice(i, i + CAP);
    await read(chunk.map(row => (log(row.active && enabled ? 'yes' : 'no'), 'fixed')));
    await read(chunk.map(row => (log(row.active && enabled ? 'yes' : 'no'), row.id)));
  }
}
