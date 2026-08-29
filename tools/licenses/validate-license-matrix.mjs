import { readFile } from "node:fs/promises";
import { pathToFileURL } from "node:url";

import Ajv2020 from "ajv/dist/2020.js";

function isUri(value) {
  try {
    const parsed = new URL(value);
    return ["https:", "http:"].includes(parsed.protocol);
  } catch {
    return false;
  }
}

export function validateLicenseMatrix(schema, matrix) {
  const ajv = new Ajv2020({ allErrors: true, strict: true });
  ajv.addFormat("uri", { type: "string", validate: isUri });
  ajv.addFormat("date-time", {
    type: "string",
    validate: (value) => /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d+)?(?:Z|[+-]\d{2}:\d{2})$/u.test(value) && !Number.isNaN(Date.parse(value)),
  });
  const validateSchema = ajv.compile(schema);
  const errors = [];
  if (!validateSchema(matrix)) {
    errors.push(...(validateSchema.errors ?? []).map((error) => `${error.instancePath || "/"} ${error.message}`));
    return { valid: false, errors };
  }

  const ids = new Set();
  for (const candidate of matrix.candidates) {
    if (ids.has(candidate.candidate_id)) errors.push(`duplicate candidate_id ${candidate.candidate_id}`);
    ids.add(candidate.candidate_id);
    const lanes = Object.values(candidate.lanes);
    if (candidate.decision === "approved_for_spike" && lanes.some((lane) => !["approved", "not_applicable"].includes(lane.status))) {
      errors.push(`${candidate.candidate_id} cannot be approved while a lane is blocked or rejected`);
    }
    if (candidate.decision !== "approved_for_spike" && candidate.blockers.length === 0) {
      errors.push(`${candidate.candidate_id} requires an explicit blocker`);
    }
    if (candidate.gated && (candidate.manual_gate !== "MG-002" || candidate.download_authorized)) {
      errors.push(`${candidate.candidate_id} violates gated-download policy`);
    }
  }
  return { valid: errors.length === 0, errors };
}

async function main() {
  const [schemaPath, matrixPath] = process.argv.slice(2);
  if (!schemaPath || !matrixPath) throw new Error("Usage: validate-license-matrix <schema> <matrix>");
  const schema = JSON.parse(await readFile(schemaPath, "utf8"));
  const matrix = JSON.parse(await readFile(matrixPath, "utf8"));
  const result = validateLicenseMatrix(schema, matrix);
  if (!result.valid) {
    for (const error of result.errors) console.error(error);
    process.exitCode = 1;
    return;
  }
  console.log(`VALID ${matrixPath} candidates=${matrix.candidates.length} model_bytes_downloaded=${matrix.model_bytes_downloaded}`);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await main();
