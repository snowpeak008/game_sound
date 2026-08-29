import { createHash } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, resolve } from "node:path";
import { pathToFileURL } from "node:url";

import Ajv2020 from "ajv/dist/2020.js";

import { canonicalJson, sha256Canonical } from "../jobs/generation-job-ledger.mjs";

export const MUSIC_QUALITY_SCHEMA_FILES = Object.freeze({
  lyric_design_brief: "lyric-design-brief.v1.schema.json",
  lyric_candidate: "lyric-candidate.v1.schema.json",
  lyric_human_selection: "lyric-human-selection.v1.schema.json",
  local_model_capability: "local-model-capability.v1.schema.json",
  generation_admission: "generation-admission.v1.schema.json",
  music_quality_generation_plan: "music-quality-generation-plan.v1.schema.json",
  music_section_assembly: "music-section-assembly.v1.schema.json",
  acestep_modelpack_intake: "acestep-modelpack-intake.v1.schema.json",
  music_generation_attempt_ledger: "music-generation-attempt-ledger.v1.schema.json",
  music_audio_derivative: "music-audio-derivative.v1.schema.json",
  music_technical_quality: "music-technical-quality.v1.schema.json",
  music_quality_review_pack: "music-quality-review-pack.v1.schema.json",
  music_quality_review_record: "music-quality-review-record.v1.schema.json",
  music_quality_review_aggregate: "music-quality-review-aggregate.v1.schema.json",
  vocal_performance_brief: "vocal-performance-brief.v1.schema.json",
  remediation_taxonomy: "music-remediation-taxonomy.v1.schema.json"
});

const root = resolve(import.meta.dirname, "..", "..");
const themes = Object.freeze({
  "party-reunion-60s-zh": {
    viewpoint: "第一人称，邀请亲友进入同一段当下的庆祝",
    emotionArc: ["熟悉的相聚", "放下烦恼", "共同举杯", "温暖收束"],
    imagery: ["门厅灯光", "厨房热气", "旧照片", "碰杯", "同一拍心跳"],
    banned: ["烟火般的爱", "命运安排", "永远不分开"],
    rhymeHints: ["副歌以 ang 韵收束", "每句 7–12 个汉字，避免连续四字口号", "Bridge 保留可唱的短句"],
    role: "清晰、温暖的普通话主唱；副歌可加入节制的多人和声",
    range: "中音区至明亮高音区",
    breath: ["主歌保留自然换气", "咬字优先于装饰性转音", "副歌句尾保持元音延展"],
    verseChorus: ["主歌亲密且叙述性", "副歌打开声场但不挤压主唱"],
    harmony: ["副歌只在关键词加入轻量群唱", "禁止持续堆叠导致字词不可辨"],
    sections: [["Intro", "建立家庭聚会的实景", 2], ["Verse1", "交代进入场景与人物", 4], ["PreChorus", "把叙事推向共同庆祝", 2], ["Chorus", "给出可记住的相聚核心句", 4], ["Bridge", "降低密度，保留人与人的连接", 2], ["Outro", "温暖落点", 1]]
  },
  "love-after-separation-60s-zh": {
    viewpoint: "第一人称，在分离后的房间里承认失去并缓慢离开",
    emotionArc: ["雨夜克制", "记忆触发", "副歌承认遗憾", "孤单但不煽情地放下"],
    imagery: ["窗边雨线", "未熄的晚灯", "空房间", "背影", "被风吹散的名字"],
    banned: ["撕心裂肺", "没有你我会死", "海枯石烂"],
    rhymeHints: ["主歌使用 i/ing 韵的近似收束", "每句 7–13 个汉字，保留停顿", "副歌先具体后抽象，避免重复抽象名词"],
    role: "贴近麦克风、克制的普通话主唱；副歌允许有限的情绪抬升",
    range: "低中音区起句，副歌上行但不尖薄",
    breath: ["停顿服务于失语感而非空白", "辅音清晰，避免吞字", "长音不要颤抖过度"],
    verseChorus: ["主歌贴近且节制", "副歌提升动态与音区，但不以喊叫代替情绪"],
    harmony: ["副歌尾句可用低密度三度和声", "主歌保持单人叙述"],
    sections: [["Intro", "在雨声意象中落位", 2], ["Verse1", "交代分离后的房间", 4], ["PreChorus", "承认想念的脆弱", 2], ["Chorus", "表达具体遗憾", 5], ["Bridge", "把名字交给风，转向离开", 2], ["Outro", "留出克制的告别", 2]]
  }
});

export async function loadMusicQualitySchema(name, { projectRoot = root } = {}) {
  const filename = MUSIC_QUALITY_SCHEMA_FILES[name];
  if (!filename) throw new Error(`Unknown music quality schema: ${name}`);
  return JSON.parse(await readFile(resolve(projectRoot, "schemas/music", filename), "utf8"));
}

export function validateMusicQualityContract(schema, value) {
  const validate = new Ajv2020({ allErrors: true, strict: true }).compile(schema);
  const valid = validate(value);
  const errors = valid ? [] : (validate.errors ?? []).map((error) => `${error.instancePath || "/"} ${error.message}`);
  if (valid && schema.title === "LyricCandidate v1") {
    const expected = sha256Canonical({ ...value, candidate_sha256: null });
    if (value.candidate_sha256 !== expected) errors.push("/candidate_sha256 must close over the complete candidate payload");
  }
  return { valid: errors.length === 0, errors };
}

export async function buildPx088MusicQualityContracts({ projectRoot = root, outputDir, now = () => new Date("2026-07-30T00:00:00.000Z") } = {}) {
  const outputRoot = resolve(projectRoot, outputDir ?? ".project-evidence/tests/PX-088-music-quality-contracts");
  const [briefSchema, candidateSchema, vocalSchema, taxonomySchema] = await Promise.all([
    loadMusicQualitySchema("lyric_design_brief", { projectRoot }),
    loadMusicQualitySchema("lyric_candidate", { projectRoot }),
    loadMusicQualitySchema("vocal_performance_brief", { projectRoot }),
    loadMusicQualitySchema("remediation_taxonomy", { projectRoot })
  ]);
  const entries = [];
  for (const themeId of Object.keys(themes)) {
    const presetPath = `tools/music/vocal_quality_presets/${themeId.replace(/-zh$/u, "")}.zh.json`;
    const presetBytes = await readFile(resolve(projectRoot, presetPath));
    const preset = JSON.parse(presetBytes.toString("utf8"));
    const presetSha256 = sha256Bytes(presetBytes);
    const lyricBrief = buildLyricDesignBrief({ themeId, preset, presetPath, presetSha256 });
    const vocalBrief = buildVocalPerformanceBrief({ themeId });
    assertValid(briefSchema, lyricBrief, "LyricDesignBrief");
    assertValid(vocalSchema, vocalBrief, "VocalPerformanceBrief");
    entries.push({ theme_id: themeId, lyric_design_brief: lyricBrief, vocal_performance_brief: vocalBrief, baseline: lyricBrief.baseline });
  }
  const taxonomy = buildRemediationTaxonomy();
  assertValid(taxonomySchema, taxonomy, "MusicRemediationTaxonomy");
  const manifest = {
    schema_version: 1,
    task: "PX-088",
    status: "px088_music_quality_contracts_ready_phase_b_pending",
    generated_at: now().toISOString(),
    schema_hashes: Object.fromEntries(await Promise.all(Object.entries(MUSIC_QUALITY_SCHEMA_FILES).map(async ([key, filename]) => [key, sha256Bytes(await readFile(resolve(projectRoot, "schemas/music", filename)))]))),
    themes: entries.map((entry) => ({
      theme_id: entry.theme_id,
      lyric_design_brief_id: entry.lyric_design_brief.brief_id,
      vocal_performance_brief_id: entry.vocal_performance_brief.brief_id,
      baseline: entry.baseline
    })),
    remediation_taxonomy_id: taxonomy.taxonomy_id,
    boundaries: boundaries()
  };
  await writeJson(resolve(outputRoot, "contracts.json"), { schema_version: 1, themes: entries, remediation_taxonomy: taxonomy });
  await writeJson(resolve(outputRoot, "manifest.json"), manifest);
  return { outputRoot, manifest, contracts: { themes: entries, remediation_taxonomy: taxonomy }, schemas: { briefSchema, candidateSchema, vocalSchema, taxonomySchema } };
}

export function buildLyricDesignBrief({ themeId, preset, presetPath, presetSha256 }) {
  const definition = themeDefinition(themeId);
  return {
    schema_version: "1.0.0",
    brief_id: `lyric-brief-${themeId}`,
    theme_id: themeId,
    title: preset.title,
    language: "zh-CN",
    narrative_viewpoint: definition.viewpoint,
    emotion_arc: definition.emotionArc,
    sections: definition.sections.map(([section_id, functionName, required_lines]) => ({ section_id, function: functionName, required_lines, singability_constraints: ["保持可辨的普通话咬字", "每行避免无意义填充词"] })),
    imagery: definition.imagery,
    banned_cliches: definition.banned,
    rhyme_rhythm_hints: definition.rhymeHints,
    source: { content_source: presetPath, source_sha256: presetSha256, allowed_use_status: "source_development_authorized" },
    baseline: { preset_path: presetPath, preset_sha256: presetSha256, lyrics_sha256: sha256Text(preset.lyrics) }
  };
}

export function buildVocalPerformanceBrief({ themeId }) {
  const definition = themeDefinition(themeId);
  return {
    schema_version: "1.0.0",
    brief_id: `vocal-brief-${themeId}`,
    theme_id: themeId,
    role: definition.role,
    range: definition.range,
    breath_and_diction: definition.breath,
    emotion_arc: definition.emotionArc,
    verse_chorus_difference: definition.verseChorus,
    double_and_harmony: definition.harmony,
    prohibited_artifacts: ["明显电音伪影", "吞字", "破音", "不自然呼吸循环"],
    dynamic_bounds: { minimum_dbfs: -42, maximum_dbfs: -1, max_section_jump_db: 5 },
    capability_boundary: "requirement_only_not_a_model_control_guarantee"
  };
}

export function buildRemediationTaxonomy() {
  const entries = [
    ["lyrics_semantics", ["time_range", "quoted_line", "narrative_gap"], ["revise_lyrics", "regenerate_after_human_selection"], ["叙事推进、具体意象与跑题情况"]],
    ["lyrics_singability", ["line_id", "phrase_count", "diction_note"], ["revise_lyrics", "adjust_section_mapping"], ["逐行可唱性、换气与咬字"]],
    ["vocal_expression", ["time_range", "section_id", "human_observation"], ["regenerate_after_human_selection"], ["主副歌情绪差异与动态"]],
    ["vocal_timbre", ["time_range", "human_observation"], ["regenerate_after_human_selection", "repaint_if_admitted"], ["音色稳定性、清晰度与伪影"]],
    ["arrangement_density", ["section_id", "time_range", "human_observation"], ["regenerate_after_human_selection", "adjust_design_plan"], ["层次是否遮蔽人声"]],
    ["structure_progression", ["section_id", "time_range", "plan_delta"], ["adjust_design_plan", "regenerate_after_human_selection"], ["动机、节奏或配器是否真实发展"]],
    ["mix_dynamics", ["time_range", "technical_metric", "human_observation"], ["regenerate_after_human_selection", "repaint_if_admitted"], ["响度跳变、声道与整体听感"]],
    ["distortion_artifact", ["time_range", "technical_metric", "human_observation"], ["repaint_if_admitted", "regenerate_after_human_selection"], ["削波、局部电子伪影和破音"]]
  ];
  return { schema_version: "1.0.0", taxonomy_id: "music-quality-remediation-v1", categories: entries.map(([category, evidence_fields, allowed_actions, human_relisten_focus]) => ({ category, evidence_fields, allowed_actions, human_relisten_focus })) };
}

export function makeLyricCandidate({ brief, revision, sections, contentSource }) {
  const value = {
    schema_version: "1.0.0",
    candidate_id: `lyric-${brief.theme_id}-r${revision}`,
    brief_id: brief.brief_id,
    revision,
    language: "zh-CN",
    sections,
    content_source: contentSource,
    allowed_use_status: "source_development_authorized",
    source_sha256: brief.source.source_sha256,
    candidate_sha256: null
  };
  value.candidate_sha256 = sha256Canonical(value);
  return value;
}

function themeDefinition(themeId) {
  const definition = themes[themeId];
  if (!definition) throw new Error(`Unsupported music quality theme: ${themeId}`);
  return definition;
}

function assertValid(schema, value, label) {
  const result = validateMusicQualityContract(schema, value);
  if (!result.valid) throw new Error(`${label} failed schema validation: ${result.errors.join("; ")}`);
}

function boundaries() {
  return {
    local_offline_source_development: true,
    model_inference_run: false,
    model_download_attempted: false,
    terms_accepted_by_ai: false,
    human_scores_written: false,
    project_document_written: false,
    provider_green: false,
    can_replace_mg003: false
  };
}

async function writeJson(path, value) {
  await mkdir(dirname(path), { recursive: true });
  await writeFile(path, `${JSON.stringify(value, null, 2)}\n`, "utf8");
}

function sha256Bytes(value) {
  return createHash("sha256").update(value).digest("hex");
}

function sha256Text(value) {
  return sha256Bytes(Buffer.from(value, "utf8"));
}

async function main() {
  const result = await buildPx088MusicQualityContracts();
  console.log(JSON.stringify({ status: result.manifest.status, manifest_path: `${result.outputRoot.replaceAll("\\", "/")}/manifest.json` }, null, 2));
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  main().catch((error) => { console.error(error); process.exitCode = 1; });
}
