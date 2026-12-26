import { generateStaticParams } from "../app/books/[id]/route";
import { generateSitemaps } from "../app/books/sitemap";
import { generateImageMetadata } from "../app/books/opengraph-image";
console.log(generateStaticParams(), generateSitemaps(), generateImageMetadata());
