import { createContext } from "react";
import { makeTable } from "view-store";
import { describeView } from "../lib/with-session";

function RowView() {
  return <tr />;
}
const pair = (left: number) => ({ left });

export const Session = createContext(null);
export const Columns = makeTable({ columns: 2 });
export const Described = describeView(RowView);
export const Pair = pair(1);
