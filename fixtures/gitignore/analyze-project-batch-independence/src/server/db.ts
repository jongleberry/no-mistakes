export interface Row {
  id: string;
}
export const save = (row: Row) => row.id;
export const load = (id: string): Row => ({ id });
