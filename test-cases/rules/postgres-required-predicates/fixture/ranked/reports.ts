export function historical() {
  return `SELECT p.id
    -- no-mistakes-disable-next-line postgres-required-predicates: include retired badges
    FROM players p
    JOIN badges b ON b.player = p.id`;
}

export function joined() {
  return `SELECT p.id
    FROM players p
    -- no-mistakes-disable-next-line postgres-required-predicates: include retired badges
    JOIN badges b ON b.player = p.id`;
}
