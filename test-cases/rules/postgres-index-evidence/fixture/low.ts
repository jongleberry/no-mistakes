import { query } from "db";

query("SELECT a.code FROM entries a JOIN labels b ON lower(a.code) = lower(b.code)");
query("SELECT a.code FROM entries a JOIN labels b ON lower(a.label) = lower(b.label)");
query("SELECT a.code FROM entries a JOIN labels b ON lower(a.missing) = lower(b.code)");
query("SELECT a.code FROM entries a JOIN labels b ON lower(a.code) = lower(b.missing)");
query("SELECT a.code FROM entries a JOIN labels b ON lower(coalesce(a.code, a.missing)) = lower(b.code)");
query("SELECT a.code FROM entries a JOIN label_view b ON lower(a.label) = lower(b.label)");
