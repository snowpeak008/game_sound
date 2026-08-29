#!/usr/bin/env node
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { dirname, relative, resolve } from "node:path";

import { validateAtomicExtractionPlan, sha256Canonical } from "./system-interaction-standard-contract.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const planPath = resolve(root, process.argv[2] ?? "schemas/sfx/qualification/system-interaction-atomic-action-extraction-plan.v1.json");
const outputRoot = resolve(root, process.argv[3] ?? "outputs/sfx-batch65/system-interaction-atomic-action-review-v1");
const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");
const repoPath = (path) => relative(root, path).replaceAll("\\", "/");
const require = (condition, message) => { if (!condition) throw new Error(message); };

function writeAtomic(path, bytes) {
  mkdirSync(dirname(path), { recursive: true });
  const temporary = `${path}.tmp`;
  writeFileSync(temporary, bytes);
  renameSync(temporary, path);
}

function readCanonicalPcm24Stereo(path) {
  const bytes = readFileSync(path);
  require(bytes.length >= 44 && bytes.toString("ascii", 0, 4) === "RIFF" && bytes.toString("ascii", 8, 12) === "WAVE", `${path}: RIFF/WAVE required`);
  require(bytes.readUInt32LE(4) + 8 === bytes.length, `${path}: RIFF size mismatch`);
  let offset = 12;
  let format = null;
  let data = null;
  while (offset + 8 <= bytes.length) {
    const id = bytes.toString("ascii", offset, offset + 4);
    const size = bytes.readUInt32LE(offset + 4);
    const start = offset + 8;
    const end = start + size;
    require(end <= bytes.length, `${path}: truncated WAV chunk`);
    if (id === "fmt ") {
      require(format === null && size >= 16, `${path}: invalid fmt chunk`);
      format = {
        audioFormat: bytes.readUInt16LE(start), channels: bytes.readUInt16LE(start + 2),
        sampleRate: bytes.readUInt32LE(start + 4), byteRate: bytes.readUInt32LE(start + 8),
        blockAlign: bytes.readUInt16LE(start + 12), bits: bytes.readUInt16LE(start + 14),
      };
    } else if (id === "data") {
      require(data === null, `${path}: duplicate data chunk`);
      data = bytes.subarray(start, end);
    }
    offset = end + (size & 1);
  }
  require(format && data, `${path}: fmt/data chunks required`);
  require(format.audioFormat === 1 && format.channels === 2 && format.sampleRate === 48000 && format.bits === 24, `${path}: PCM24/48k/stereo required`);
  require(format.blockAlign === 6 && format.byteRate === 288000 && data.length % 6 === 0, `${path}: PCM framing mismatch`);
  return { bytes, data, frameCount: data.length / 6 };
}

function encodeCanonicalWav(data) {
  const output = Buffer.alloc(44 + data.length);
  output.write("RIFF", 0, "ascii"); output.writeUInt32LE(output.length - 8, 4); output.write("WAVE", 8, "ascii");
  output.write("fmt ", 12, "ascii"); output.writeUInt32LE(16, 16); output.writeUInt16LE(1, 20);
  output.writeUInt16LE(2, 22); output.writeUInt32LE(48000, 24); output.writeUInt32LE(288000, 28);
  output.writeUInt16LE(6, 32); output.writeUInt16LE(24, 34); output.write("data", 36, "ascii");
  output.writeUInt32LE(data.length, 40); data.copy(output, 44);
  return output;
}

function sliceWithBoundaryFade(source, startFrame, endFrame, fadeFrames) {
  require(Number.isInteger(startFrame) && Number.isInteger(endFrame) && 0 <= startFrame && startFrame < endFrame && endFrame <= source.frameCount, "slice frame bounds invalid");
  const frameCount = endFrame - startFrame;
  require(frameCount > fadeFrames * 2, "slice too short for boundary fade");
  const data = Buffer.from(source.data.subarray(startFrame * 6, endFrame * 6));
  for (let frame = 0; frame < frameCount; frame += 1) {
    const gain = Math.min(1, (frame + 1) / fadeFrames, (frameCount - frame) / fadeFrames);
    if (gain === 1) continue;
    for (let channel = 0; channel < 2; channel += 1) {
      const offset = frame * 6 + channel * 3;
      const sample = data.readIntLE(offset, 3);
      const faded = Math.max(-8388608, Math.min(8388607, Math.round(sample * gain)));
      data.writeIntLE(faded, offset, 3);
    }
  }
  return encodeCanonicalWav(data);
}

function metrics(wav) {
  const parsed = readCanonicalPcm24Stereo(wav);
  let peak = 0;
  let sum = 0;
  let sumSquares = 0;
  const count = parsed.data.length / 3;
  for (let offset = 0; offset < parsed.data.length; offset += 3) {
    const value = parsed.data.readIntLE(offset, 3) / 8388608;
    peak = Math.max(peak, Math.abs(value)); sum += value; sumSquares += value * value;
  }
  const db = (value) => Math.max(-144, 20 * Math.log10(Math.max(value, 10 ** (-144 / 20))));
  return { frameCount: parsed.frameCount, samplePeakDbfs: Number(db(peak).toFixed(9)), rmsDbfs: Number(db(Math.sqrt(sumSquares / count)).toFixed(9)), dcOffset: Number((sum / count).toFixed(12)) };
}

const planBytes = readFileSync(planPath);
const plan = JSON.parse(planBytes);
const errors = validateAtomicExtractionPlan(plan);
require(errors.length === 0, `extraction plan invalid:\n${errors.join("\n")}`);
const algorithmActual = sha256(readFileSync(resolve(root, "tools/sfx/build-system-interaction-atomic-review-pack.mjs")));
require(algorithmActual === plan.algorithm.algorithmSourceSha256, "extraction algorithm source hash drifted");
mkdirSync(resolve(outputRoot, "audits"), { recursive: true });

const packItems = [];
for (const item of plan.items) {
  const sourcePath = resolve(root, item.sourceWavPath);
  const scorePath = resolve(root, item.sourceScorePath);
  require(existsSync(sourcePath) && existsSync(scorePath), `${item.actionId}: source evidence missing`);
  const sourceBytes = readFileSync(sourcePath);
  const scoreBytes = readFileSync(scorePath);
  require(sha256(sourceBytes) === item.sourceWavSha256, `${item.actionId}: source WAV hash drifted`);
  require(sha256(scoreBytes) === item.sourceScoreSha256, `${item.actionId}: source score hash drifted`);
  const score = JSON.parse(scoreBytes);
  const phase = score.phases.find(({ phase_id: phaseId }) => phaseId === item.sourcePhaseId);
  require(phase, `${item.actionId}: source phase missing`);
  require(Math.round(phase.start_ms * 48) === item.phaseStartFrame && Math.round((phase.start_ms + phase.duration_ms) * 48) === item.phaseEndFrame, `${item.actionId}: score frame binding drifted`);
  const source = readCanonicalPcm24Stereo(sourcePath);
  const excerptBytes = sliceWithBoundaryFade(source, item.sliceStartFrame, item.sliceEndFrame, plan.algorithm.boundaryFadeFrames);
  const excerptPath = resolve(outputRoot, item.outputFile);
  writeAtomic(excerptPath, excerptBytes);
  const sourceCopyPath = resolve(outputRoot, `source-${item.themeId}-${item.sourceEventId}.wav`);
  if (!existsSync(sourceCopyPath)) writeAtomic(sourceCopyPath, sourceBytes);
  else require(sha256(readFileSync(sourceCopyPath)) === item.sourceWavSha256, `${item.actionId}: local source copy drifted`);
  const realization = {
    algorithmId: plan.algorithm.algorithmId, algorithmSourceSha256: plan.algorithm.algorithmSourceSha256,
    actionId: item.actionId, sourceWavSha256: item.sourceWavSha256, sourceScoreSha256: item.sourceScoreSha256,
    sourcePhaseId: item.sourcePhaseId, phaseStartFrame: item.phaseStartFrame, phaseEndFrame: item.phaseEndFrame,
    sliceStartFrame: item.sliceStartFrame, sliceEndFrame: item.sliceEndFrame, boundaryFadeFrames: plan.algorithm.boundaryFadeFrames,
  };
  const realizationSha256 = sha256Canonical(realization);
  const excerptSha256 = sha256(excerptBytes);
  const measured = metrics(excerptPath);
  require(measured.samplePeakDbfs <= 0 && measured.samplePeakDbfs > -90 && measured.rmsDbfs > -100 && Math.abs(measured.dcOffset) <= 0.05, `${item.actionId}: technical metric bounds failed`);
  const audit = {
    contract: "timbre_system_interaction_atomic_action_technical_receipt_v1",
    actionId: item.actionId, themeId: item.themeId, sourceEventId: item.sourceEventId, sourcePhaseId: item.sourcePhaseId,
    sourceWavSha256: item.sourceWavSha256, sourceScoreSha256: item.sourceScoreSha256,
    realizationSha256, excerptWavSha256: excerptSha256, sampleRateHz: 48000, channels: 2, sampleWidthBits: 24,
    sliceStartFrame: item.sliceStartFrame, sliceEndFrame: item.sliceEndFrame, outputFrameCount: measured.frameCount,
    boundaryFadeFrames: plan.algorithm.boundaryFadeFrames, samplePeakDbfs: measured.samplePeakDbfs,
    rmsDbfs: measured.rmsDbfs, dcOffset: measured.dcOffset, machinePassed: true,
    humanMeaningQualificationGranted: false, validatedLibraryWriteAuthorized: false,
  };
  const auditPath = resolve(outputRoot, "audits", `${item.actionId}.technical-receipt.json`);
  const auditBytes = Buffer.from(`${JSON.stringify(audit, null, 2)}\n`, "utf8");
  writeAtomic(auditPath, auditBytes);
  packItems.push({
    order: item.order, actionId: item.actionId, themeId: item.themeId, meaning: item.meaning,
    sourceEventId: item.sourceEventId, sourcePhaseId: item.sourcePhaseId,
    sourceFullWav: repoPath(sourceCopyPath), sourceFullWavSha256: item.sourceWavSha256,
    excerptWav: repoPath(excerptPath), excerptWavSha256: excerptSha256,
    realizationSha256, technicalAuditReceipt: repoPath(auditPath), technicalAuditReceiptSha256: sha256(auditBytes),
  });
}

const pack = {
  contract: "timbre_system_interaction_atomic_action_review_pack_v1",
  packageId: "system_interaction_atomic_action_review_batch65_v1", contentSha256: "",
  extractionPlanSha256: sha256(planBytes), sourceApprovalManifest: "system-interaction-standard-stage0-approval-2026-08-23",
  status: "pending_human_atomic_review", productionReachable: false, combinationAuthorizationGranted: false,
  validatedLibraryWriteAuthorized: false, items: packItems,
};
const content = structuredClone(pack); delete content.contentSha256; pack.contentSha256 = sha256Canonical(content);
writeAtomic(resolve(outputRoot, "review-pack.json"), Buffer.from(`${JSON.stringify(pack, null, 2)}\n`, "utf8"));
writeAtomic(resolve(outputRoot, "review-manifest.json"), Buffer.from(`${JSON.stringify(pack, null, 2)}\n`, "utf8"));
writeAtomic(resolve(outputRoot, "review.html"), Buffer.from(`<!doctype html>
<html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Batch 65 · 动作原子评审</title><style>
body{font-family:system-ui,sans-serif;background:#11151b;color:#e9eef5;margin:0}.wrap{max-width:980px;margin:auto;padding:28px}.card{background:#1a2029;border:1px solid #344052;border-radius:14px;padding:20px;margin:18px 0}h1{font-size:26px}h2{font-size:20px}.hint{color:#aeb9c8}.row{display:grid;grid-template-columns:1fr 1fr;gap:16px}audio{width:100%}label{display:block;margin:9px 0}textarea{width:100%;min-height:80px;background:#0e1319;color:#fff;border:1px solid #465267;border-radius:8px;padding:10px;box-sizing:border-box}.decision{display:flex;gap:18px}button{background:#4f7cff;color:white;border:0;border-radius:9px;padding:12px 22px;font-weight:700}.status{margin-left:12px}@media(max-width:700px){.row{grid-template-columns:1fr}}
</style></head><body><main class="wrap"><h1>系统音效动作原子评审 · 4 项</h1>
<p class="hint">只判断片段本身是否可作为同主题参考动作。本轮不授权组合、不写正式动作库、不代表主题完成。请先听完整锚点理解上下文，再听原子片段。</p><div id="items"></div><button id="save">保存到项目</button><span class="status" id="status"></span></main>
<script type="module">
const pack=await fetch('./review-pack.json',{cache:'no-store'}).then(r=>r.json());const root=document.querySelector('#items');
for(const item of pack.items){const c=document.createElement('section');c.className='card';c.dataset.action=item.actionId;c.innerHTML=\`<h2>\${item.order}. \${item.actionId}</h2><p><strong>目标含义：</strong>\${item.meaning}</p><p class="hint">来源：\${item.themeId} / \${item.sourceEventId} / \${item.sourcePhaseId}</p><div class="row"><div><strong>完整 A 级锚点</strong><audio controls preload="metadata" src="\${item.sourceFullWav.split('/').at(-1)}"></audio></div><div><strong>提取的动作原子</strong><audio controls preload="metadata" src="\${item.excerptWav.split('/').at(-1)}"></audio></div></div><div class="decision"><label><input required type="radio" name="d-\${item.actionId}" value="accepted_for_reference">接受为参考</label><label><input required type="radio" name="d-\${item.actionId}" value="rejected">拒绝</label></div><label><input type="checkbox" data-field="meaningRecognizable">动作含义可辨认</label><label><input type="checkbox" data-field="materialBelievable">材料/声源可信</label><label><input type="checkbox" data-field="unexpectedSourceAbsent">没有意外物体、杂音或错误联想</label><label><input type="checkbox" data-field="reusableWithinTheme">可在同主题内作为参考原子复用</label><label>重复舒适度 <select data-field="repetitionComfortScore"><option value="">请选择</option><option>1</option><option>2</option><option>3</option><option>4</option><option>5</option></select></label><label>文字说明（必填）<textarea data-field="notes" maxlength="1000"></textarea></label>\`;root.append(c)}
document.querySelector('#save').onclick=async()=>{try{const decisions=pack.items.map(item=>{const c=document.querySelector(\`[data-action="\${item.actionId}"]\`);const chosen=c.querySelector('input[type=radio]:checked');const notes=c.querySelector('[data-field=notes]').value.trim();const score=Number(c.querySelector('[data-field=repetitionComfortScore]').value);if(!chosen||!notes||!score)throw new Error(\`\${item.actionId} 尚未填完整\`);return{actionId:item.actionId,decision:chosen.value,meaningRecognizable:c.querySelector('[data-field=meaningRecognizable]').checked,materialBelievable:c.querySelector('[data-field=materialBelievable]').checked,unexpectedSourceAbsent:c.querySelector('[data-field=unexpectedSourceAbsent]').checked,reusableWithinTheme:c.querySelector('[data-field=reusableWithinTheme]').checked,repetitionComfortScore:score,notes}});const payload={contract:'timbre_system_interaction_atomic_action_review_submission_v1',packageId:pack.packageId,packageContentSha256:pack.contentSha256,reviewer:{kind:'human',reviewedAtUtc:new Date().toISOString()},decisions,humanReviewComplete:true,combinationAuthorizationGranted:false,validatedLibraryWriteAuthorized:false};const response=await fetch('/submit',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(payload)});const result=await response.json();if(!response.ok)throw new Error(result.message??result.error);document.querySelector('#status').textContent='已保存：'+result.responseFile}catch(error){document.querySelector('#status').textContent='保存失败：'+error.message}}
</script></body></html>`, "utf8"));
console.log(JSON.stringify({ status: "built_pending_human_atomic_review", outputRoot: repoPath(outputRoot), packageId: pack.packageId, contentSha256: pack.contentSha256, itemCount: pack.items.length }, null, 2));
