import sql from "sql-template-strings";
import { query } from "@example/db";

export function wrongOrder(
  shipmentIds: string[],
  revisions: number[],
  partIds: string[],
  states: string[],
) {
  return query(sql`/* wrongOrder */
    INSERT INTO shipment_parts (shipment_id, revision, part_id, state)
    SELECT * FROM unnest(${shipmentIds}::uuid[], ${revisions}::integer[], ${partIds}::uuid[], ${states}::text[])
    ORDER BY 2, 1, 3
    ON CONFLICT (shipment_id, revision, part_id) DO UPDATE SET state = EXCLUDED.state`);
}

export function missingOrder(
  shipmentIds: string[],
  revisions: number[],
  partIds: string[],
  states: string[],
) {
  return query(sql`/* missingOrder */
    INSERT INTO shipment_parts (shipment_id, revision, part_id, state)
    SELECT * FROM unnest(${shipmentIds}::uuid[], ${revisions}::integer[], ${partIds}::uuid[], ${states}::text[])
    ON CONFLICT (shipment_id, revision, part_id) DO UPDATE SET state = EXCLUDED.state`);
}

export function differentColumnCount(
  shipmentIds: string[],
  revisions: number[],
  partIds: string[],
) {
  return query(sql`/* differentColumnCount */
    INSERT INTO shipment_parts (shipment_id, revision, part_id, state)
    SELECT * FROM unnest(${shipmentIds}::uuid[], ${revisions}::integer[], ${partIds}::uuid[])
    ORDER BY 1, 2, 3
    ON CONFLICT (shipment_id, revision, part_id) DO UPDATE SET state = EXCLUDED.state`);
}

export function aliasedWrongOrder(
  shipmentIds: string[],
  revisions: number[],
  partIds: string[],
  states: string[],
) {
  return query(sql`/* aliasedWrongOrder */
    INSERT INTO shipment_parts (shipment_id, revision, part_id, state)
    SELECT * FROM unnest(${shipmentIds}::uuid[], ${revisions}::integer[], ${partIds}::uuid[], ${states}::text[]) AS s(shipment_id, revision, part_id, state)
    ORDER BY 2, 1, 3
    ON CONFLICT (shipment_id, revision, part_id) DO UPDATE SET state = EXCLUDED.state`);
}
