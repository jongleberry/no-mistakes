import styles from "./styles.css?inline";
import shader from "./shader.glsl?raw";
import fontUrl from "@/assets/font.woff2?url";
import Worker from "./worker.ts?worker";
import sql from "./schema.sql?raw";
import gql from "./query.graphql?raw";
import cfg from "./config.yaml?raw";
import doc from "./doc.mdx#section";
import { localValue } from "@/util";
import { localValue as hashValue } from "#local/util";
import missingCss from "./missing.css?inline";
import missingFont from "@/missing.woff2?url";

export const all = [styles, shader, fontUrl, Worker, sql, gql, cfg, doc, localValue, hashValue, missingCss, missingFont];
