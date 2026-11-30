// Checks every .gltf and .glb in a folder with the Khronos glTF Validator
// and fails when any file has an error (warnings and infos are listed).
// Usage: node tools/gltf-validator/validate.mjs <folder>
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import validator from "gltf-validator";

const folder = process.argv[2];
if (!folder) {
  console.error("usage: node validate.mjs <folder>");
  process.exit(2);
}
const files = readdirSync(folder).filter((f) => /\.(gltf|glb)$/i.test(f)).sort();
if (files.length === 0) {
  console.error(`no glTF files in ${folder}`);
  process.exit(2);
}
let failed = 0;
for (const name of files) {
  const bytes = new Uint8Array(readFileSync(join(folder, name)));
  const report = await validator.validateBytes(bytes, { uri: name, maxIssues: 100 });
  const issues = report.issues;
  console.log(`${name}: ${issues.numErrors} errors, ${issues.numWarnings} warnings, ${issues.numInfos} infos`);
  for (const m of issues.messages.filter((m) => m.severity <= 1)) {
    const kind = m.severity === 0 ? "error" : "warning";
    console.log(`  ${kind} ${m.code} ${m.pointer ?? ""}: ${m.message}`);
  }
  if (issues.numErrors > 0) failed += 1;
}
if (failed > 0) {
  console.error(`${failed} of ${files.length} file(s) have validator errors`);
  process.exit(1);
}
