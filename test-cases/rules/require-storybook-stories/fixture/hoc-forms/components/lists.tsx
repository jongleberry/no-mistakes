import { makeTable, observer } from "view-store";

const fields = ["name", "age"];
const Cell = () => <td />;
const withRows = (Inner: () => JSX.Element) => () => fields.map((field) => <Inner key={field} />);

// An array of elements is not a component.
export const COLUMNS = fields.map((field) => <th key={field} />);
export const CELLS = fields.flatMap((field) => <td key={field} />);
export const SHOWN = fields.filter((field) => field !== "age").map((field) => <th key={field} />);
export const SKELETON_ROWS = Array.from({ length: 5 }, (_, index) => <tr key={index} />);
export const TABLE = makeTable(fields.map((field) => <th key={field} />));

// The wrapped component is still judged, also when it renders a list.
export const Observed = observer(Cell);
export const Rows = withRows(Cell);
