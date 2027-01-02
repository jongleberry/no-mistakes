import { useRemote } from "remote";
export function List({ rows, readOnly }) {
  const { pending, run } = useRemote();
  return rows.map(({ id }) => (
    <button disabled={readOnly || pending === id} onClick={() => run(id)} />
  ));
}
