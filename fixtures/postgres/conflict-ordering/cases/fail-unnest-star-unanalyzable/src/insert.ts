import sql from "sql-template-strings";
import { query } from "@example/db";

export function joinSource(
  shipmentIds: string[],
  revisions: number[],
  partIds: string[],
  states: string[],
) {
  return query(sql`/* joinSource */
    INSERT INTO shipment_parts (shipment_id, revision, part_id, state)
    SELECT * FROM unnest(${shipmentIds}::uuid[], ${revisions}::integer[]) AS a(shipment_id, revision)
    CROSS JOIN unnest(${partIds}::uuid[], ${states}::text[]) AS b(part_id, state)
    ORDER BY 1, 2, 3
    ON CONFLICT (shipment_id, revision, part_id) DO NOTHING`);
}

export function secondSource(
  shipmentIds: string[],
  revisions: number[],
  partIds: string[],
  states: string[],
) {
  return query(sql`/* secondSource */
    INSERT INTO shipment_parts (shipment_id, revision, part_id, state)
    SELECT * FROM unnest(${shipmentIds}::uuid[], ${revisions}::integer[]), unnest(${partIds}::uuid[], ${states}::text[])
    ORDER BY 1, 2, 3
    ON CONFLICT (shipment_id, revision, part_id) DO NOTHING`);
}

export function unknownTableStar() {
  return query(sql`/* unknownTableStar */
    INSERT INTO shipment_parts (shipment_id, revision, part_id, state)
    SELECT * FROM pending_shipment_parts
    ORDER BY 1, 2, 3
    ON CONFLICT (shipment_id, revision, part_id) DO NOTHING`);
}

export function multiDimArray(
  shipmentIds: string[][],
  revisions: number[],
  partIds: string[],
  states: string[],
) {
  return query(sql`/* multiDimArray */
    INSERT INTO shipment_parts (shipment_id, revision, part_id, state)
    SELECT * FROM unnest(${shipmentIds}::uuid[][], ${revisions}::integer[], ${partIds}::uuid[], ${states}::text[])
    ORDER BY 1, 2, 3
    ON CONFLICT (shipment_id, revision, part_id) DO NOTHING`);
}

export function untypedArray(
  shipmentIds: string[],
  revisions: number[],
  partIds: string[],
  states: string[],
) {
  return query(sql`/* untypedArray */
    INSERT INTO shipment_parts (shipment_id, revision, part_id, state)
    SELECT * FROM unnest(${shipmentIds}, ${revisions}::integer[], ${partIds}::uuid[], ${states}::text[])
    ORDER BY 1, 2, 3
    ON CONFLICT (shipment_id, revision, part_id) DO NOTHING`);
}

export function customTypeArray(
  rows: unknown[],
  revisions: number[],
  partIds: string[],
  states: string[],
) {
  return query(sql`/* customTypeArray */
    INSERT INTO shipment_parts (shipment_id, revision, part_id, state)
    SELECT * FROM unnest(${rows}::part_record[], ${revisions}::integer[], ${partIds}::uuid[], ${states}::text[])
    ORDER BY 1, 2, 3
    ON CONFLICT (shipment_id, revision, part_id) DO NOTHING`);
}
