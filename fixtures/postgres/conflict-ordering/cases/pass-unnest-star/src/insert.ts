import sql from "sql-template-strings";
import { query } from "@example/db";

export function stageParts(
  shipmentIds: string[],
  revisions: number[],
  partIds: string[],
  states: string[],
) {
  return query(sql`/* stageParts */
    INSERT INTO shipment_parts (shipment_id, revision, part_id, state)
    SELECT * FROM unnest(${shipmentIds}::uuid[], ${revisions}::integer[], ${partIds}::uuid[], ${states}::text[])
    ORDER BY 1, 2, 3
    ON CONFLICT (shipment_id, revision, part_id) DO UPDATE SET state = EXCLUDED.state`);
}

export function stagePartsAliasedPositional(
  shipmentIds: string[],
  revisions: number[],
  partIds: string[],
  states: string[],
) {
  return query(sql`/* stagePartsAliasedPositional */
    INSERT INTO shipment_parts (shipment_id, revision, part_id, state)
    SELECT * FROM unnest(${shipmentIds}::uuid[], ${revisions}::integer[], ${partIds}::uuid[], ${states}::text[]) AS s(shipment_id, revision, part_id, state)
    ORDER BY 1, 2, 3
    ON CONFLICT (shipment_id, revision, part_id) DO UPDATE SET state = EXCLUDED.state`);
}

export function stagePartsAliasedNamed(
  shipmentIds: string[],
  revisions: number[],
  partIds: string[],
  states: string[],
) {
  return query(sql`/* stagePartsAliasedNamed */
    INSERT INTO shipment_parts (shipment_id, revision, part_id, state)
    SELECT * FROM unnest(${shipmentIds}::uuid[], ${revisions}::integer[], ${partIds}::uuid[], ${states}::text[]) AS s(shipment_id, revision, part_id, state)
    ORDER BY s.shipment_id, s.revision, s.part_id
    ON CONFLICT (shipment_id, revision, part_id) DO UPDATE SET state = EXCLUDED.state`);
}

export function stagePartsQualifiedStar(
  shipmentIds: string[],
  revisions: number[],
  partIds: string[],
  states: string[],
) {
  return query(sql`/* stagePartsQualifiedStar */
    INSERT INTO shipment_parts (shipment_id, revision, part_id, state)
    SELECT s.* FROM unnest(${shipmentIds}::uuid[], ${revisions}::integer[], ${partIds}::uuid[], ${states}::text[]) AS s(shipment_id, revision, part_id, state)
    ORDER BY shipment_id, revision, part_id
    ON CONFLICT (shipment_id, revision, part_id) DO UPDATE SET state = EXCLUDED.state`);
}
