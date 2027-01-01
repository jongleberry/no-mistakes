import { Card } from "remote";
import { useRemote } from "remote";
export function List({ rows }) {
  const { pending, run } = useRemote();
  return rows.map((row) => <Card row={row} busy={pending === row.id} run={() => run(row.id)} />);
}
