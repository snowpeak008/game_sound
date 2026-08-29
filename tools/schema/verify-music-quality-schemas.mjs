import { readdir, readFile } from "node:fs/promises";
import { resolve } from "node:path";

const root = resolve(import.meta.dirname, "..", "..");
const schemasRoot = resolve(root, "schemas/music");
const required = new Set([
  "lyric-design-brief.v1.schema.json",
  "lyric-candidate.v1.schema.json",
  "vocal-performance-brief.v1.schema.json",
  "music-remediation-taxonomy.v1.schema.json",
  "lyric-human-selection.v1.schema.json",
  "local-model-capability.v1.schema.json",
  "generation-admission.v1.schema.json",
  "music-quality-generation-plan.v1.schema.json",
  "music-section-assembly.v1.schema.json",
  "acestep-modelpack-intake.v1.schema.json",
  "music-generation-attempt-ledger.v1.schema.json",
  "music-audio-derivative.v1.schema.json",
  "music-technical-quality.v1.schema.json",
  "music-quality-review-pack.v1.schema.json",
  "music-quality-review-record.v1.schema.json",
  "music-quality-review-aggregate.v1.schema.json"
]);

const filenames = new Set((await readdir(schemasRoot)).filter((name) => name.endsWith(".schema.json")));
for (const filename of required) if (!filenames.has(filename)) throw new Error(`Missing required music quality schema: ${filename}`);
for (const filename of required) {
  const schema = JSON.parse(await readFile(resolve(schemasRoot, filename), "utf8"));
  assertStrictObjects(schema, filename, "#");
}
console.log(`PASS ${required.size} strict music quality schemas`);

function assertStrictObjects(value, filename, pointer) {
  if (Array.isArray(value)) {
    value.forEach((item, index) => assertStrictObjects(item, filename, `${pointer}/${index}`));
    return;
  }
  if (!value || typeof value !== "object") return;
  if (value.type === "object" || value.properties) {
    if (value.additionalProperties !== false) throw new Error(`${filename}${pointer} must set additionalProperties:false`);
  }
  for (const [key, nested] of Object.entries(value)) assertStrictObjects(nested, filename, `${pointer}/${key}`);
}
