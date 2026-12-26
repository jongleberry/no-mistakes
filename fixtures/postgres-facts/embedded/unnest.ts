import { sql } from "@orchard/db";

export const picks = sql`
  SELECT * FROM unnest(ARRAY[(SELECT id FROM orchard_posts)]) ids(id)
  JOIN orchard_eligible e ON e.post_id = ids.id
`;
