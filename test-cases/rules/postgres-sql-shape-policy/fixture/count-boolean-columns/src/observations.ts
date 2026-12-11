import { query } from "@fixture/sensor-db";

export function countMeasurements() {
  return query(`SELECT
    COUNT(is_calibrated),
    COUNT(sample_size)
  FROM sensor_readings`);
}
