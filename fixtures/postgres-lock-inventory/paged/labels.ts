export const LABEL = "l.title";
const EXTRA = `
  LEFT JOIN bins b ON b.id = i.bin_id
`;
export function joins(kind: "item" | "cart") {
  switch (kind) {
    case "item": return `LEFT JOIN labels l ON l.id = i.label_id${EXTRA}`;
    case "cart": return "LEFT JOIN labels l ON l.id = c.label_id";
    default: throw new Error();
  }
}
