use std::{
    collections::{BTreeMap, HashSet},
    sync::{Arc, Mutex},
};

use serde::{Deserialize, Serialize};
use timbre_domain::{
    AssetId, ExtensionValue, ProjectAsset, ProjectAssetKind, ProjectDocument, RightsRecordId,
};

use crate::{
    SystemInteractionAssetClockPort, SystemInteractionCandidatePipeline,
    SystemInteractionCandidatePipelineError, SystemInteractionCandidatePreflightReceiptV1,
    SystemInteractionEventId, SystemInteractionEventScoreV1,
    SystemInteractionMachineApprovedReviewCandidateV1, SystemInteractionManagedAssetWriterPort,
    SystemInteractionProjectAssetRegistration, VerifiedSystemInteractionCandidateRenderer,
};

const REVIEW_PACK_CONTRACT: &str = "timbre_system_interaction_candidate_review_pack_v1";
const HUMAN_REVIEW_CONTRACT: &str = "timbre_system_interaction_candidate_human_review_v1";
const REVIEWED_ASSET_SCHEMA_VERSION: &str = "1.0.0";
pub const SYSTEM_INTERACTION_REVIEWED_ASSET_EXTENSION_KEY: &str =
    "timbre.system-interaction-reviewed-assets";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionCandidateReviewPackItemV1 {
    pub slot_id: String,
    pub candidate_event_id: String,
    pub candidate_score_sha256: String,
    pub candidate_wav_sha256: String,
    pub preflight_receipt_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionProductionCellTargetV1 {
    pub event_id: SystemInteractionEventId,
    pub style_id: String,
}

impl SystemInteractionProductionCellTargetV1 {
    fn validate_for_theme(
        &self,
        theme_id: &str,
    ) -> Result<(), SystemInteractionCandidatePipelineError> {
        if !crate::system_interaction_theme_style_target_allowed(theme_id, &self.style_id) {
            return Err(error(
                "candidate theme is not authorized for the requested production style target",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionCandidateReviewPackManifestV1 {
    pub contract: String,
    pub package_id: String,
    pub package_sha256: String,
    pub theme_id: String,
    pub anchor_event_id: String,
    pub production_target: SystemInteractionProductionCellTargetV1,
    pub production_reachable: bool,
    pub items: Vec<SystemInteractionCandidateReviewPackItemV1>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct SystemInteractionCandidateReviewPackContentV1 {
    contract: String,
    theme_id: String,
    anchor_event_id: String,
    production_target: SystemInteractionProductionCellTargetV1,
    production_reachable: bool,
    items: Vec<SystemInteractionCandidateReviewPackItemV1>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct BoundReviewAudioV1 {
    slot_id: String,
    receipt: SystemInteractionCandidatePreflightReceiptV1,
    anchor_score: SystemInteractionEventScoreV1,
    candidate_score: SystemInteractionEventScoreV1,
    wav_bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemInteractionCandidateReviewPackV1 {
    manifest: SystemInteractionCandidateReviewPackManifestV1,
    audio: Vec<BoundReviewAudioV1>,
}

impl SystemInteractionCandidateReviewPackV1 {
    /// Builds a deterministic review package exclusively from machine-approved candidates.
    ///
    /// # Errors
    ///
    /// Returns a fail-closed error for an empty/mixed/duplicated package or invalid receipt hash.
    pub fn build(
        production_target: SystemInteractionProductionCellTargetV1,
        candidates: Vec<SystemInteractionMachineApprovedReviewCandidateV1>,
    ) -> Result<Self, SystemInteractionCandidatePipelineError> {
        if candidates.is_empty() || candidates.len() > 8 {
            return Err(error(
                "review pack must contain one to eight machine-approved candidates",
            ));
        }
        let mut audio = candidates
            .into_iter()
            .map(|candidate| {
                let (receipt, wav_bytes, anchor_score, candidate_score) = candidate.into_parts();
                let candidate_wav_sha256 =
                    receipt.candidate_wav_sha256.clone().ok_or_else(|| {
                        error("machine-approved candidate is missing its WAV identity")
                    })?;
                let preflight_receipt_sha256 = crate::canonical_sha256(&receipt)
                    .map_err(|source| error(format!("hash preflight receipt: {source}")))?;
                Ok((
                    receipt,
                    wav_bytes,
                    anchor_score,
                    candidate_score,
                    candidate_wav_sha256,
                    preflight_receipt_sha256,
                ))
            })
            .collect::<Result<Vec<_>, SystemInteractionCandidatePipelineError>>()?;
        audio.sort_by(|left, right| left.0.candidate_event_id.cmp(&right.0.candidate_event_id));
        let theme_id = audio[0].0.theme_id.clone();
        let anchor_event_id = audio[0].0.anchor_event_id.clone();
        production_target.validate_for_theme(&theme_id)?;
        let mut event_ids = HashSet::new();
        let mut score_hashes = HashSet::new();
        let mut wav_hashes = HashSet::new();
        if audio.iter().any(|(receipt, _, _, _, wav_sha256, _)| {
            receipt.theme_id != theme_id
                || receipt.anchor_event_id != anchor_event_id
                || !receipt.passed
                || !receipt.review_pack_allowed
                || !event_ids.insert(receipt.candidate_event_id.as_str())
                || !score_hashes.insert(receipt.candidate_score_sha256.as_str())
                || !wav_hashes.insert(wav_sha256.as_str())
        }) {
            return Err(error(
                "review pack candidates must be approved, unique, and bound to one theme anchor",
            ));
        }
        let items = audio
            .iter()
            .enumerate()
            .map(
                |(index, (receipt, _, _, _, wav_sha256, preflight_sha256))| {
                    SystemInteractionCandidateReviewPackItemV1 {
                        slot_id: format!("candidate_{:02}", index + 1),
                        candidate_event_id: receipt.candidate_event_id.clone(),
                        candidate_score_sha256: receipt.candidate_score_sha256.clone(),
                        candidate_wav_sha256: wav_sha256.clone(),
                        preflight_receipt_sha256: preflight_sha256.clone(),
                    }
                },
            )
            .collect::<Vec<_>>();
        let content = SystemInteractionCandidateReviewPackContentV1 {
            contract: REVIEW_PACK_CONTRACT.to_owned(),
            theme_id: theme_id.clone(),
            anchor_event_id: anchor_event_id.clone(),
            production_target: production_target.clone(),
            production_reachable: false,
            items: items.clone(),
        };
        let package_sha256 = crate::canonical_sha256(&content)
            .map_err(|source| error(format!("hash review package: {source}")))?;
        let package_id = format!("system_review_{}", &package_sha256[..16]);
        let bound_audio = audio
            .into_iter()
            .zip(&items)
            .map(
                |((receipt, wav_bytes, anchor_score, candidate_score, _, _), item)| {
                    BoundReviewAudioV1 {
                        slot_id: item.slot_id.clone(),
                        receipt,
                        anchor_score,
                        candidate_score,
                        wav_bytes,
                    }
                },
            )
            .collect();
        Ok(Self {
            manifest: SystemInteractionCandidateReviewPackManifestV1 {
                contract: REVIEW_PACK_CONTRACT.to_owned(),
                package_id,
                package_sha256,
                theme_id,
                anchor_event_id,
                production_target,
                production_reachable: false,
                items,
            },
            audio: bound_audio,
        })
    }

    #[must_use]
    pub const fn manifest(&self) -> &SystemInteractionCandidateReviewPackManifestV1 {
        &self.manifest
    }

    /// Reads audio only through the exact package and slot binding.
    ///
    /// # Errors
    ///
    /// Returns an error for a stale package identity or unknown slot.
    pub fn read_audio(
        &self,
        package_sha256: &str,
        slot_id: &str,
    ) -> Result<&[u8], SystemInteractionCandidatePipelineError> {
        if package_sha256 != self.manifest.package_sha256 {
            return Err(error("review audio request is bound to a stale package"));
        }
        self.audio
            .iter()
            .find(|audio| audio.slot_id == slot_id)
            .map(|audio| audio.wav_bytes.as_slice())
            .ok_or_else(|| error("review audio slot is not in the bound package"))
    }

    /// Converts a strict positive human decision into a non-forgeable reviewed candidate.
    ///
    /// # Errors
    ///
    /// Returns an error for stale hashes, a negative/uncertain decision, or unsafe notes.
    pub fn accept_human_review(
        &self,
        submission: SystemInteractionCandidateHumanReviewV1,
    ) -> Result<SystemInteractionHumanApprovedCandidateV1, SystemInteractionCandidatePipelineError>
    {
        submission.validate_positive()?;
        if submission.package_id != self.manifest.package_id
            || submission.package_sha256 != self.manifest.package_sha256
            || submission.production_target != self.manifest.production_target
        {
            return Err(error(
                "human review is not bound to the current review package",
            ));
        }
        let (item, audio) = self
            .manifest
            .items
            .iter()
            .zip(&self.audio)
            .find(|(item, audio)| {
                item.slot_id == submission.slot_id && item.slot_id == audio.slot_id
            })
            .ok_or_else(|| error("human review slot is not in the current review package"))?;
        if item.candidate_score_sha256 != submission.candidate_score_sha256
            || item.candidate_wav_sha256 != submission.candidate_wav_sha256
            || item.preflight_receipt_sha256 != submission.preflight_receipt_sha256
        {
            return Err(error(
                "human review candidate hashes do not match the review package",
            ));
        }
        let human_review_sha256 = crate::canonical_sha256(&submission)
            .map_err(|source| error(format!("hash human review: {source}")))?;
        Ok(SystemInteractionHumanApprovedCandidateV1 {
            theme_id: audio.receipt.theme_id.clone(),
            anchor_event_id: audio.receipt.anchor_event_id.clone(),
            candidate_event_id: audio.receipt.candidate_event_id.clone(),
            candidate_score_sha256: audio.receipt.candidate_score_sha256.clone(),
            engine_source_sha256: audio
                .receipt
                .engine_source_sha256
                .clone()
                .expect("machine approval binds engine source"),
            candidate_wav_sha256: item.candidate_wav_sha256.clone(),
            preflight_receipt_sha256: item.preflight_receipt_sha256.clone(),
            review_pack_sha256: self.manifest.package_sha256.clone(),
            human_review_sha256,
            anchor_score: audio.anchor_score.clone(),
            candidate_score: audio.candidate_score.clone(),
            preflight_receipt: audio.receipt.clone(),
            review_pack_manifest: self.manifest.clone(),
            human_review: submission,
            wav_bytes: audio.wav_bytes.clone(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemInteractionCandidateQualityTier {
    Reject,
    Marginal,
    Solid,
    Exceptional,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemInteractionCandidateDecisionConfidence {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionCandidateHumanReviewV1 {
    pub contract: String,
    pub review_id: String,
    pub reviewer_id: String,
    pub package_id: String,
    pub package_sha256: String,
    pub slot_id: String,
    pub candidate_score_sha256: String,
    pub candidate_wav_sha256: String,
    pub preflight_receipt_sha256: String,
    pub production_target: SystemInteractionProductionCellTargetV1,
    pub event_clarity: bool,
    pub causal_coherence: bool,
    pub comfort: bool,
    pub repetition_suitable: bool,
    pub production_usable: bool,
    pub theme_cohesive: bool,
    pub quality_tier: SystemInteractionCandidateQualityTier,
    pub decision_confidence: SystemInteractionCandidateDecisionConfidence,
    pub notes: String,
}

impl SystemInteractionCandidateHumanReviewV1 {
    fn validate_positive(&self) -> Result<(), SystemInteractionCandidatePipelineError> {
        if self.contract != HUMAN_REVIEW_CONTRACT
            || !valid_token(&self.review_id)
            || !valid_token(&self.reviewer_id)
            || !valid_token(&self.package_id)
            || !valid_token(&self.slot_id)
            || ![
                &self.package_sha256,
                &self.candidate_score_sha256,
                &self.candidate_wav_sha256,
                &self.preflight_receipt_sha256,
            ]
            .into_iter()
            .all(|value| valid_sha256(value))
            || self.notes.chars().count() > 1_000
            || self.notes.chars().any(char::is_control)
        {
            return Err(error("human review contract is invalid"));
        }
        if !self.event_clarity
            || !self.causal_coherence
            || !self.comfort
            || !self.repetition_suitable
            || !self.production_usable
            || !self.theme_cohesive
            || !matches!(
                self.quality_tier,
                SystemInteractionCandidateQualityTier::Solid
                    | SystemInteractionCandidateQualityTier::Exceptional
            )
            || self.decision_confidence != SystemInteractionCandidateDecisionConfidence::High
        {
            return Err(error(
                "only a solid high-confidence all-positive review can promote a candidate asset",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemInteractionHumanApprovedCandidateV1 {
    theme_id: String,
    anchor_event_id: String,
    candidate_event_id: String,
    candidate_score_sha256: String,
    engine_source_sha256: String,
    candidate_wav_sha256: String,
    preflight_receipt_sha256: String,
    review_pack_sha256: String,
    human_review_sha256: String,
    anchor_score: SystemInteractionEventScoreV1,
    candidate_score: SystemInteractionEventScoreV1,
    preflight_receipt: SystemInteractionCandidatePreflightReceiptV1,
    review_pack_manifest: SystemInteractionCandidateReviewPackManifestV1,
    human_review: SystemInteractionCandidateHumanReviewV1,
    wav_bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemInteractionReviewedCandidateAssetReceiptV1 {
    pub schema_version: String,
    pub theme_id: String,
    pub anchor_event_id: String,
    pub candidate_event_id: String,
    pub asset_id: String,
    pub media_sha256: String,
    pub anchor_score_sha256: String,
    pub candidate_score_sha256: String,
    pub engine_source_sha256: String,
    pub preflight_receipt_sha256: String,
    pub review_pack_sha256: String,
    pub human_review_sha256: String,
    pub project_revision: u64,
    pub idempotent_replay: bool,
    pub production_ready: bool,
    pub production_registry_update_required: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionReviewedCandidateAssetLineageV1 {
    pub schema_version: String,
    pub asset_id: String,
    pub media_sha256: String,
    pub theme_id: String,
    pub anchor_event_id: String,
    pub candidate_event_id: String,
    pub anchor_score_sha256: String,
    pub candidate_score_sha256: String,
    pub engine_source_sha256: String,
    pub preflight_receipt_sha256: String,
    pub review_pack_sha256: String,
    pub human_review_sha256: String,
    pub production_target: SystemInteractionProductionCellTargetV1,
    pub anchor_score: SystemInteractionEventScoreV1,
    pub candidate_score: SystemInteractionEventScoreV1,
    pub preflight_receipt: SystemInteractionCandidatePreflightReceiptV1,
    pub review_pack_manifest: SystemInteractionCandidateReviewPackManifestV1,
    pub human_review: SystemInteractionCandidateHumanReviewV1,
    pub production_ready: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SystemInteractionReviewedAssetExtensionV1 {
    schema_version: String,
    assets: BTreeMap<String, SystemInteractionReviewedCandidateAssetLineageV1>,
}

pub trait SystemInteractionReviewedCandidateAssetRegistrarPort: Send + Sync {
    /// Registers the asset and complete reviewed-candidate lineage in one durable CAS operation.
    ///
    /// # Errors
    ///
    /// Returns an error for identity conflicts, invalid lineage, or persistence failure.
    fn register_reviewed_candidate_asset(
        &self,
        asset: ProjectAsset,
        lineage: SystemInteractionReviewedCandidateAssetLineageV1,
        saved_at: &str,
    ) -> Result<
        SystemInteractionProjectAssetRegistration,
        crate::SystemInteractionAssetPersistenceError,
    >;
}

#[derive(Clone)]
pub struct SystemInteractionReviewedCandidateAssetService {
    writer: Arc<dyn SystemInteractionManagedAssetWriterPort>,
    registrar: Arc<dyn SystemInteractionReviewedCandidateAssetRegistrarPort>,
    clock: Arc<dyn SystemInteractionAssetClockPort>,
}

impl std::fmt::Debug for SystemInteractionReviewedCandidateAssetService {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SystemInteractionReviewedCandidateAssetService")
            .finish_non_exhaustive()
    }
}

impl SystemInteractionReviewedCandidateAssetService {
    #[must_use]
    pub fn new(
        writer: Arc<dyn SystemInteractionManagedAssetWriterPort>,
        registrar: Arc<dyn SystemInteractionReviewedCandidateAssetRegistrarPort>,
        clock: Arc<dyn SystemInteractionAssetClockPort>,
    ) -> Self {
        Self {
            writer,
            registrar,
            clock,
        }
    }

    /// Persists a human-approved candidate as a reviewed project asset.
    ///
    /// This does not mutate the embedded production registry. A reviewed candidate remains
    /// unreachable from standard templates until its complete evidence is frozen in a future
    /// registry revision.
    ///
    /// # Errors
    ///
    /// Returns an error for managed storage, hash conflict, or ProjectDocument registration.
    pub fn promote(
        &self,
        candidate: SystemInteractionHumanApprovedCandidateV1,
    ) -> Result<
        SystemInteractionReviewedCandidateAssetReceiptV1,
        SystemInteractionCandidatePipelineError,
    > {
        let identity = format!(
            "{}:{}:{}:{}",
            candidate.theme_id,
            candidate.candidate_event_id,
            candidate.candidate_score_sha256,
            candidate.human_review_sha256
        );
        let asset_id = AssetId::parse(deterministic_uuid(&identity, "asset"))
            .map_err(|source| error(format!("create reviewed candidate asset id: {source}")))?;
        let rights_record_id = RightsRecordId::parse(deterministic_uuid(&identity, "rights"))
            .map_err(|source| error(format!("create reviewed candidate rights id: {source}")))?;
        let relative_path = format!(
            "generated/system-interaction/reviewed/{}--{}--{}.wav",
            candidate.theme_id,
            candidate.candidate_event_id,
            &candidate.candidate_wav_sha256[..16]
        );
        self.writer
            .write_verified(
                &relative_path,
                &candidate.wav_bytes,
                &candidate.candidate_wav_sha256,
            )
            .map_err(|source| error(format!("persist reviewed candidate WAV: {source}")))?;
        let frame_count = pcm24_stereo_frame_count(&candidate.wav_bytes)?;
        let asset = ProjectAsset::new(
            asset_id.clone(),
            ProjectAssetKind::Generated,
            relative_path,
            candidate.candidate_wav_sha256.clone(),
            rights_record_id,
            2,
            frame_count,
        )
        .map_err(|source| error(format!("create reviewed candidate project asset: {source}")))?;
        let lineage = SystemInteractionReviewedCandidateAssetLineageV1 {
            schema_version: REVIEWED_ASSET_SCHEMA_VERSION.to_owned(),
            asset_id: asset_id.as_str().to_owned(),
            media_sha256: candidate.candidate_wav_sha256.clone(),
            theme_id: candidate.theme_id.clone(),
            anchor_event_id: candidate.anchor_event_id.clone(),
            candidate_event_id: candidate.candidate_event_id.clone(),
            anchor_score_sha256: candidate.preflight_receipt.anchor_score_sha256.clone(),
            candidate_score_sha256: candidate.candidate_score_sha256.clone(),
            engine_source_sha256: candidate.engine_source_sha256.clone(),
            preflight_receipt_sha256: candidate.preflight_receipt_sha256.clone(),
            review_pack_sha256: candidate.review_pack_sha256.clone(),
            human_review_sha256: candidate.human_review_sha256.clone(),
            production_target: candidate.review_pack_manifest.production_target.clone(),
            anchor_score: candidate.anchor_score.clone(),
            candidate_score: candidate.candidate_score.clone(),
            preflight_receipt: candidate.preflight_receipt.clone(),
            review_pack_manifest: candidate.review_pack_manifest.clone(),
            human_review: candidate.human_review.clone(),
            production_ready: false,
        };
        let registration = self
            .registrar
            .register_reviewed_candidate_asset(asset, lineage, &self.clock.now_rfc3339())
            .map_err(|source| {
                error(format!(
                    "register reviewed candidate project asset: {source}"
                ))
            })?;
        Ok(SystemInteractionReviewedCandidateAssetReceiptV1 {
            schema_version: REVIEWED_ASSET_SCHEMA_VERSION.to_owned(),
            theme_id: candidate.theme_id,
            anchor_event_id: candidate.anchor_event_id,
            candidate_event_id: candidate.candidate_event_id,
            asset_id: asset_id.as_str().to_owned(),
            media_sha256: candidate.candidate_wav_sha256,
            anchor_score_sha256: candidate.preflight_receipt.anchor_score_sha256,
            candidate_score_sha256: candidate.candidate_score_sha256,
            engine_source_sha256: candidate.engine_source_sha256,
            preflight_receipt_sha256: candidate.preflight_receipt_sha256,
            review_pack_sha256: candidate.review_pack_sha256,
            human_review_sha256: candidate.human_review_sha256,
            project_revision: registration.project_revision,
            idempotent_replay: !registration.created,
            production_ready: false,
            production_registry_update_required: true,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemInteractionCandidateDevelopmentOverviewV1 {
    pub available: bool,
    pub renderer_source_sha256: String,
    pub supported_render_functions: Vec<String>,
    pub machine_preflight_required: bool,
    pub human_review_required: bool,
    pub automatic_production_qualification: bool,
}

pub struct SystemInteractionCandidateDevelopmentService {
    pipeline: SystemInteractionCandidatePipeline<VerifiedSystemInteractionCandidateRenderer>,
    packs: Mutex<BTreeMap<String, SystemInteractionCandidateReviewPackV1>>,
    asset_service: SystemInteractionReviewedCandidateAssetService,
}

impl std::fmt::Debug for SystemInteractionCandidateDevelopmentService {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SystemInteractionCandidateDevelopmentService")
            .field(
                "renderer_source_sha256",
                &VerifiedSystemInteractionCandidateRenderer::source_sha256(),
            )
            .finish_non_exhaustive()
    }
}

impl SystemInteractionCandidateDevelopmentService {
    #[must_use]
    pub fn new(asset_service: SystemInteractionReviewedCandidateAssetService) -> Self {
        Self {
            pipeline: SystemInteractionCandidatePipeline::new(
                VerifiedSystemInteractionCandidateRenderer,
            ),
            packs: Mutex::new(BTreeMap::new()),
            asset_service,
        }
    }

    #[must_use]
    pub fn overview(&self) -> SystemInteractionCandidateDevelopmentOverviewV1 {
        SystemInteractionCandidateDevelopmentOverviewV1 {
            available: true,
            renderer_source_sha256: VerifiedSystemInteractionCandidateRenderer::source_sha256(),
            supported_render_functions:
                VerifiedSystemInteractionCandidateRenderer::supported_render_functions()
                    .iter()
                    .map(|value| (*value).to_owned())
                    .collect(),
            machine_preflight_required: true,
            human_review_required: true,
            automatic_production_qualification: false,
        }
    }

    /// Renders one strict event score, runs machine preflight, and creates its opaque review pack.
    ///
    /// # Errors
    ///
    /// Returns an error before retaining audio unless both scores and every machine gate pass.
    pub fn prepare_review(
        &self,
        anchor_score_json: &str,
        candidate_score_json: &str,
        production_target: SystemInteractionProductionCellTargetV1,
    ) -> Result<
        SystemInteractionCandidateReviewPackManifestV1,
        SystemInteractionCandidatePipelineError,
    > {
        let anchor = crate::SystemInteractionEventScoreV1::parse_json(anchor_score_json)
            .map_err(|source| error(format!("parse anchor event score: {source}")))?;
        let candidate = crate::SystemInteractionEventScoreV1::parse_json(candidate_score_json)
            .map_err(|source| error(format!("parse candidate event score: {source}")))?;
        let approved = self
            .pipeline
            .execute(&anchor, &candidate)?
            .into_review_candidate()?;
        let pack =
            SystemInteractionCandidateReviewPackV1::build(production_target, vec![approved])?;
        let manifest = pack.manifest().clone();
        let mut packs = self
            .packs
            .lock()
            .map_err(|_| error("candidate review pack store is poisoned"))?;
        if packs.len() >= 16 && !packs.contains_key(&manifest.package_sha256) {
            return Err(error(
                "candidate review pack store reached its bounded capacity",
            ));
        }
        packs.insert(manifest.package_sha256.clone(), pack);
        Ok(manifest)
    }

    /// Reads one machine-approved package-bound WAV for Desktop playback.
    ///
    /// # Errors
    ///
    /// Returns an error for a missing/stale package or slot.
    pub fn read_review_audio(
        &self,
        package_sha256: &str,
        slot_id: &str,
    ) -> Result<Vec<u8>, SystemInteractionCandidatePipelineError> {
        let packs = self
            .packs
            .lock()
            .map_err(|_| error("candidate review pack store is poisoned"))?;
        let pack = packs
            .get(package_sha256)
            .ok_or_else(|| error("candidate review package is unavailable or stale"))?;
        pack.read_audio(package_sha256, slot_id).map(<[u8]>::to_vec)
    }

    /// Binds an exact positive human decision and persists a reviewed, non-production asset.
    ///
    /// # Errors
    ///
    /// Returns an error for a stale package, negative/uncertain review, hash drift, or persistence
    /// failure. No submission can grant production eligibility.
    pub fn submit_human_review(
        &self,
        submission: SystemInteractionCandidateHumanReviewV1,
    ) -> Result<
        SystemInteractionReviewedCandidateAssetReceiptV1,
        SystemInteractionCandidatePipelineError,
    > {
        let approved = {
            let packs = self
                .packs
                .lock()
                .map_err(|_| error("candidate review pack store is poisoned"))?;
            let pack = packs
                .get(&submission.package_sha256)
                .ok_or_else(|| error("candidate review package is unavailable or stale"))?;
            pack.accept_human_review(submission)?
        };
        self.asset_service.promote(approved)
    }
}

/// Revalidates the complete reviewed-candidate lineage whenever a ProjectDocument is loaded.
///
/// # Errors
///
/// Returns an error for malformed extension data, unresolved assets, or hash/identity drift.
pub fn validate_known_system_interaction_reviewed_asset_extension(
    document: &ProjectDocument,
) -> Result<(), crate::SystemInteractionAssetPersistenceError> {
    let Some(value) = document
        .extensions()
        .get(SYSTEM_INTERACTION_REVIEWED_ASSET_EXTENSION_KEY)
    else {
        return Ok(());
    };
    let extension = decode_reviewed_asset_extension(value)?;
    validate_reviewed_asset_extension(document, &extension)
}

/// Returns one fully revalidated reviewed-candidate lineage from the authoritative document.
///
/// # Errors
///
/// Returns an error for a malformed extension or an unknown reviewed asset identity.
pub fn system_interaction_reviewed_candidate_lineage(
    document: &ProjectDocument,
    asset_id: &str,
) -> Result<
    SystemInteractionReviewedCandidateAssetLineageV1,
    crate::SystemInteractionAssetPersistenceError,
> {
    validate_known_system_interaction_reviewed_asset_extension(document)?;
    let value = document
        .extensions()
        .get(SYSTEM_INTERACTION_REVIEWED_ASSET_EXTENSION_KEY)
        .ok_or_else(|| persistence_error("reviewed candidate extension is absent"))?;
    decode_reviewed_asset_extension(value)?
        .assets
        .get(asset_id)
        .cloned()
        .ok_or_else(|| persistence_error("reviewed candidate asset identity is unknown"))
}

/// Upserts one reviewed asset and its complete lineage into the same mutable document snapshot.
///
/// The caller must commit that snapshot through a CAS boundary.
///
/// # Errors
///
/// Returns an error for any asset/lineage conflict or invalid extension state.
pub fn upsert_system_interaction_reviewed_candidate_asset(
    document: &mut ProjectDocument,
    asset: ProjectAsset,
    lineage: SystemInteractionReviewedCandidateAssetLineageV1,
    saved_at: &str,
) -> Result<bool, crate::SystemInteractionAssetPersistenceError> {
    let mut extension = match document
        .extensions()
        .get(SYSTEM_INTERACTION_REVIEWED_ASSET_EXTENSION_KEY)
    {
        Some(value) => decode_reviewed_asset_extension(value)?,
        None => SystemInteractionReviewedAssetExtensionV1 {
            schema_version: REVIEWED_ASSET_SCHEMA_VERSION.to_owned(),
            assets: BTreeMap::new(),
        },
    };
    validate_lineage(&lineage)?;
    if lineage.asset_id != asset.asset_id().as_str() || lineage.media_sha256 != asset.media_sha256()
    {
        return Err(persistence_error(
            "reviewed candidate lineage does not match its ProjectAsset identity",
        ));
    }
    if let Some(existing) = document.assets().get(asset.asset_id())
        && existing != &asset
    {
        return Err(persistence_error(
            "reviewed candidate asset identity is already bound to different media",
        ));
    }
    if let Some(existing) = extension.assets.get(&lineage.asset_id)
        && existing != &lineage
    {
        return Err(persistence_error(
            "reviewed candidate asset lineage conflicts with its durable identity",
        ));
    }
    let created = !document.assets().contains_key(asset.asset_id());
    document
        .upsert_asset(asset, saved_at.to_owned())
        .map_err(|source| {
            persistence_error(format!("upsert reviewed candidate asset: {source}"))
        })?;
    extension.assets.insert(lineage.asset_id.clone(), lineage);
    let value =
        serde_json::from_value::<ExtensionValue>(serde_json::to_value(&extension).map_err(
            |source| persistence_error(format!("encode reviewed asset lineage: {source}")),
        )?)
        .map_err(|source| persistence_error(format!("convert reviewed asset lineage: {source}")))?;
    document
        .set_extension(
            SYSTEM_INTERACTION_REVIEWED_ASSET_EXTENSION_KEY,
            value,
            saved_at.to_owned(),
        )
        .map_err(|source| persistence_error(format!("set reviewed asset lineage: {source}")))?;
    validate_known_system_interaction_reviewed_asset_extension(document)?;
    Ok(created)
}

fn decode_reviewed_asset_extension(
    value: &ExtensionValue,
) -> Result<SystemInteractionReviewedAssetExtensionV1, crate::SystemInteractionAssetPersistenceError>
{
    serde_json::from_value(
        serde_json::to_value(value).map_err(|source| {
            persistence_error(format!("read reviewed asset extension: {source}"))
        })?,
    )
    .map_err(|source| persistence_error(format!("decode reviewed asset extension: {source}")))
}

fn validate_reviewed_asset_extension(
    document: &ProjectDocument,
    extension: &SystemInteractionReviewedAssetExtensionV1,
) -> Result<(), crate::SystemInteractionAssetPersistenceError> {
    if extension.schema_version != REVIEWED_ASSET_SCHEMA_VERSION || extension.assets.len() > 4_096 {
        return Err(persistence_error(
            "reviewed candidate asset extension version or size is invalid",
        ));
    }
    for (asset_id, lineage) in &extension.assets {
        validate_lineage(lineage)?;
        let asset = document
            .assets()
            .values()
            .find(|asset| asset.asset_id().as_str() == asset_id)
            .ok_or_else(|| persistence_error("reviewed candidate lineage asset is unresolved"))?;
        if lineage.asset_id != *asset_id || lineage.media_sha256 != asset.media_sha256() {
            return Err(persistence_error(
                "reviewed candidate lineage drifted from its ProjectAsset",
            ));
        }
    }
    Ok(())
}

fn validate_lineage(
    lineage: &SystemInteractionReviewedCandidateAssetLineageV1,
) -> Result<(), crate::SystemInteractionAssetPersistenceError> {
    if lineage.schema_version != REVIEWED_ASSET_SCHEMA_VERSION
        || lineage.production_ready
        || !valid_token(&lineage.theme_id)
        || !valid_token(&lineage.anchor_event_id)
        || !valid_token(&lineage.candidate_event_id)
        || ![
            &lineage.media_sha256,
            &lineage.anchor_score_sha256,
            &lineage.candidate_score_sha256,
            &lineage.engine_source_sha256,
            &lineage.preflight_receipt_sha256,
            &lineage.review_pack_sha256,
            &lineage.human_review_sha256,
        ]
        .into_iter()
        .all(|value| valid_sha256(value))
    {
        return Err(persistence_error(
            "reviewed candidate asset lineage contract is invalid",
        ));
    }
    AssetId::parse(&lineage.asset_id)
        .map_err(|source| persistence_error(format!("reviewed asset id is invalid: {source}")))?;
    lineage
        .production_target
        .validate_for_theme(&lineage.theme_id)
        .map_err(|source| persistence_error(source.to_string()))?;
    lineage
        .anchor_score
        .validate()
        .map_err(|source| persistence_error(format!("validate archived anchor score: {source}")))?;
    lineage.candidate_score.validate().map_err(|source| {
        persistence_error(format!("validate archived candidate score: {source}"))
    })?;
    if lineage.anchor_score.theme_id != lineage.theme_id
        || lineage.anchor_score.event_id != lineage.anchor_event_id
        || canonical_hash(&lineage.anchor_score, "anchor score")? != lineage.anchor_score_sha256
        || lineage.candidate_score.theme_id != lineage.theme_id
        || lineage.candidate_score.event_id != lineage.candidate_event_id
        || lineage.candidate_score.anchor_event_id != lineage.anchor_event_id
        || lineage.candidate_score.engine_source_sha256 != lineage.engine_source_sha256
        || canonical_hash(&lineage.candidate_score, "candidate score")?
            != lineage.candidate_score_sha256
    {
        return Err(persistence_error(
            "reviewed candidate score archive drifted from lineage identity",
        ));
    }
    let preflight = &lineage.preflight_receipt;
    if preflight.contract != crate::SYSTEM_INTERACTION_CANDIDATE_PREFLIGHT_CONTRACT
        || !preflight.passed
        || !preflight.review_pack_allowed
        || !preflight.error_codes.is_empty()
        || preflight.theme_id != lineage.theme_id
        || preflight.anchor_event_id != lineage.anchor_event_id
        || preflight.candidate_event_id != lineage.candidate_event_id
        || preflight.anchor_score_sha256 != lineage.anchor_score_sha256
        || preflight.candidate_score_sha256 != lineage.candidate_score_sha256
        || preflight.engine_source_sha256.as_deref() != Some(&lineage.engine_source_sha256)
        || preflight.candidate_wav_sha256.as_deref() != Some(&lineage.media_sha256)
        || canonical_hash(preflight, "preflight receipt")? != lineage.preflight_receipt_sha256
    {
        return Err(persistence_error(
            "reviewed candidate preflight archive drifted from lineage identity",
        ));
    }
    let manifest = &lineage.review_pack_manifest;
    let content = SystemInteractionCandidateReviewPackContentV1 {
        contract: manifest.contract.clone(),
        theme_id: manifest.theme_id.clone(),
        anchor_event_id: manifest.anchor_event_id.clone(),
        production_target: manifest.production_target.clone(),
        production_reachable: manifest.production_reachable,
        items: manifest.items.clone(),
    };
    let expected_package_sha256 = canonical_hash(&content, "review pack")?;
    if manifest.contract != REVIEW_PACK_CONTRACT
        || manifest.theme_id != lineage.theme_id
        || manifest.anchor_event_id != lineage.anchor_event_id
        || manifest.production_target != lineage.production_target
        || manifest.production_reachable
        || manifest.package_sha256 != lineage.review_pack_sha256
        || manifest.package_sha256 != expected_package_sha256
        || manifest.package_id != format!("system_review_{}", &expected_package_sha256[..16])
    {
        return Err(persistence_error(
            "reviewed candidate review-pack archive drifted from lineage identity",
        ));
    }
    lineage
        .human_review
        .validate_positive()
        .map_err(|source| persistence_error(source.to_string()))?;
    let review = &lineage.human_review;
    let item = manifest
        .items
        .iter()
        .find(|item| item.slot_id == review.slot_id)
        .ok_or_else(|| persistence_error("human review slot is absent from review pack"))?;
    if review.package_id != manifest.package_id
        || review.package_sha256 != manifest.package_sha256
        || review.production_target != lineage.production_target
        || review.candidate_score_sha256 != lineage.candidate_score_sha256
        || review.candidate_wav_sha256 != lineage.media_sha256
        || review.preflight_receipt_sha256 != lineage.preflight_receipt_sha256
        || item.candidate_event_id != lineage.candidate_event_id
        || item.candidate_score_sha256 != lineage.candidate_score_sha256
        || item.candidate_wav_sha256 != lineage.media_sha256
        || item.preflight_receipt_sha256 != lineage.preflight_receipt_sha256
        || canonical_hash(review, "human review")? != lineage.human_review_sha256
    {
        return Err(persistence_error(
            "reviewed candidate human-review archive drifted from lineage identity",
        ));
    }
    Ok(())
}

/// Revalidates the self-contained reviewed-candidate evidence bundle without consulting storage.
///
/// # Errors
///
/// Returns an error when any score, receipt, package, review, target, or canonical hash drifts.
pub fn validate_system_interaction_reviewed_candidate_lineage_identity(
    lineage: &SystemInteractionReviewedCandidateAssetLineageV1,
) -> Result<(), crate::SystemInteractionAssetPersistenceError> {
    validate_lineage(lineage)
}

fn canonical_hash<T: Serialize>(
    value: &T,
    label: &str,
) -> Result<String, crate::SystemInteractionAssetPersistenceError> {
    crate::canonical_sha256(value)
        .map_err(|source| persistence_error(format!("hash archived {label}: {source}")))
}

fn pcm24_stereo_frame_count(bytes: &[u8]) -> Result<u64, SystemInteractionCandidatePipelineError> {
    if bytes.len() < 44 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(error("reviewed candidate WAV contract is invalid"));
    }
    let mut offset = 12_usize;
    let mut frames = None;
    while offset < bytes.len() {
        let header_end = offset
            .checked_add(8)
            .filter(|end| *end <= bytes.len())
            .ok_or_else(|| error("reviewed candidate WAV chunk header is invalid"))?;
        let size = u32::from_le_bytes(
            bytes[offset + 4..header_end]
                .try_into()
                .map_err(|_| error("reviewed candidate WAV chunk size is invalid"))?,
        ) as usize;
        let payload_end = header_end
            .checked_add(size)
            .filter(|end| *end <= bytes.len())
            .ok_or_else(|| error("reviewed candidate WAV chunk payload is invalid"))?;
        if &bytes[offset..offset + 4] == b"data" {
            if frames.is_some() || size == 0 || size % 6 != 0 {
                return Err(error("reviewed candidate WAV data chunk is invalid"));
            }
            frames = Some(u64::try_from(size / 6).unwrap_or(u64::MAX));
        }
        offset = payload_end
            .checked_add(size & 1)
            .ok_or_else(|| error("reviewed candidate WAV padding is invalid"))?;
    }
    frames.ok_or_else(|| error("reviewed candidate WAV has no data chunk"))
}

fn deterministic_uuid(value: &str, namespace: &str) -> String {
    let digest = crate::music_arrangement::sha256_hex(format!("{namespace}:{value}").as_bytes());
    let mut bytes = [0_u8; 16];
    for (index, slot) in bytes.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&digest[index * 2..index * 2 + 2], 16)
            .expect("SHA-256 hex pairs are valid");
    }
    bytes[6] = (bytes[6] & 0x0f) | 0x50;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        bytes[0],
        bytes[1],
        bytes[2],
        bytes[3],
        bytes[4],
        bytes[5],
        bytes[6],
        bytes[7],
        bytes[8],
        bytes[9],
        bytes[10],
        bytes[11],
        bytes[12],
        bytes[13],
        bytes[14],
        bytes[15]
    )
}

fn valid_token(value: &str) -> bool {
    let bytes = value.as_bytes();
    (2..=96).contains(&bytes.len())
        && bytes[0].is_ascii_lowercase()
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'_')
}

fn valid_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
}

fn error(message: impl Into<String>) -> SystemInteractionCandidatePipelineError {
    SystemInteractionCandidatePipelineError::new(message)
}

fn persistence_error(message: impl Into<String>) -> crate::SystemInteractionAssetPersistenceError {
    crate::SystemInteractionAssetPersistenceError::new(message)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::{
        SystemInteractionCandidatePipeline, SystemInteractionEnginePhaseAuditV1,
        SystemInteractionEventScoreV1, SystemInteractionProjectAssetRegistration,
        SystemInteractionScoreDrivenRenderV1, SystemInteractionScoreDrivenRendererPort,
    };

    #[derive(Debug)]
    struct FakeRenderer;

    impl SystemInteractionScoreDrivenRendererPort for FakeRenderer {
        fn render_score(
            &self,
            score: &SystemInteractionEventScoreV1,
        ) -> Result<SystemInteractionScoreDrivenRenderV1, SystemInteractionCandidatePipelineError>
        {
            Ok(SystemInteractionScoreDrivenRenderV1 {
                engine_source_bytes: include_bytes!("system_interaction_candidate_renderer.rs")
                    .to_vec(),
                phase_audits: score
                    .phases
                    .iter()
                    .map(|phase| SystemInteractionEnginePhaseAuditV1 {
                        phase_id: phase.phase_id.clone(),
                        render_functions: phase.render_functions.clone(),
                        observed_noise_weight_milli: phase.noise_weight_milli,
                    })
                    .collect(),
                wav_bytes: pcm24_wav(500),
            })
        }
    }

    fn score(path: &str) -> SystemInteractionEventScoreV1 {
        let json = match path {
            "anchor" => include_str!(
                "../../../tests/fixtures/sfx/system-interaction-event-score.anchor.v1.json"
            ),
            "candidate" => include_str!(
                "../../../tests/fixtures/sfx/system-interaction-event-score.candidate.v1.json"
            ),
            _ => unreachable!(),
        };
        SystemInteractionEventScoreV1::parse_json(json).expect("score fixture")
    }

    fn pcm24_wav(duration_ms: u32) -> Vec<u8> {
        let frames = usize::try_from(duration_ms * 48).expect("frames");
        let mut data = Vec::with_capacity(frames * 6);
        for frame in 0..frames {
            let phase = frame as f64 / 48_000.0 * 440.0 * std::f64::consts::TAU;
            let sample = (phase.sin() * 0.08 * 8_388_607.0).round() as i32;
            let encoded = sample.to_le_bytes();
            data.extend_from_slice(&encoded[..3]);
            data.extend_from_slice(&encoded[..3]);
        }
        let mut wav = Vec::with_capacity(44 + data.len());
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36_u32 + u32::try_from(data.len()).unwrap()).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
        wav.extend_from_slice(&48_000_u32.to_le_bytes());
        wav.extend_from_slice(&288_000_u32.to_le_bytes());
        wav.extend_from_slice(&6_u16.to_le_bytes());
        wav.extend_from_slice(&24_u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&u32::try_from(data.len()).unwrap().to_le_bytes());
        wav.extend_from_slice(&data);
        wav
    }

    fn review_pack() -> SystemInteractionCandidateReviewPackV1 {
        let approved = SystemInteractionCandidatePipeline::new(FakeRenderer)
            .execute(&score("anchor"), &score("candidate"))
            .expect("pipeline")
            .into_review_candidate()
            .expect("machine approved");
        SystemInteractionCandidateReviewPackV1::build(production_target(), vec![approved])
            .expect("review pack")
    }

    fn production_target() -> SystemInteractionProductionCellTargetV1 {
        SystemInteractionProductionCellTargetV1 {
            event_id: SystemInteractionEventId::Confirm,
            style_id: "crystal_tech--balanced".to_owned(),
        }
    }

    fn positive_submission(
        pack: &SystemInteractionCandidateReviewPackV1,
    ) -> SystemInteractionCandidateHumanReviewV1 {
        let item = &pack.manifest().items[0];
        SystemInteractionCandidateHumanReviewV1 {
            contract: HUMAN_REVIEW_CONTRACT.to_owned(),
            review_id: "review_01".to_owned(),
            reviewer_id: "human_reviewer".to_owned(),
            package_id: pack.manifest().package_id.clone(),
            package_sha256: pack.manifest().package_sha256.clone(),
            slot_id: item.slot_id.clone(),
            candidate_score_sha256: item.candidate_score_sha256.clone(),
            candidate_wav_sha256: item.candidate_wav_sha256.clone(),
            preflight_receipt_sha256: item.preflight_receipt_sha256.clone(),
            production_target: pack.manifest().production_target.clone(),
            event_clarity: true,
            causal_coherence: true,
            comfort: true,
            repetition_suitable: true,
            production_usable: true,
            theme_cohesive: true,
            quality_tier: SystemInteractionCandidateQualityTier::Solid,
            decision_confidence: SystemInteractionCandidateDecisionConfidence::High,
            notes: "clear causal system interaction".to_owned(),
        }
    }

    #[derive(Debug, Default)]
    struct MemoryWriter {
        writes: Mutex<Vec<(String, String)>>,
    }

    impl SystemInteractionManagedAssetWriterPort for MemoryWriter {
        fn write_verified(
            &self,
            relative_path: &str,
            bytes: &[u8],
            expected_sha256: &str,
        ) -> Result<(), crate::SystemInteractionAssetPersistenceError> {
            if crate::music_arrangement::sha256_hex(bytes) != expected_sha256 {
                return Err(crate::SystemInteractionAssetPersistenceError::new(
                    "hash mismatch",
                ));
            }
            self.writes
                .lock()
                .expect("writer lock")
                .push((relative_path.to_owned(), expected_sha256.to_owned()));
            Ok(())
        }
    }

    #[derive(Debug, Default)]
    struct MemoryRegistrar;

    impl SystemInteractionReviewedCandidateAssetRegistrarPort for MemoryRegistrar {
        fn register_reviewed_candidate_asset(
            &self,
            _asset: ProjectAsset,
            _lineage: SystemInteractionReviewedCandidateAssetLineageV1,
            _saved_at: &str,
        ) -> Result<
            SystemInteractionProjectAssetRegistration,
            crate::SystemInteractionAssetPersistenceError,
        > {
            Ok(SystemInteractionProjectAssetRegistration {
                created: true,
                project_revision: 7,
            })
        }
    }

    #[derive(Debug, Default)]
    struct FixedClock;

    impl SystemInteractionAssetClockPort for FixedClock {
        fn now_rfc3339(&self) -> String {
            "2026-08-23T00:00:00Z".to_owned()
        }
    }

    #[test]
    fn review_audio_requires_machine_approved_package_and_exact_slot_binding() {
        let pack = review_pack();
        let item = &pack.manifest().items[0];
        assert!(
            !pack
                .read_audio(&pack.manifest().package_sha256, &item.slot_id)
                .expect("bound audio")
                .is_empty()
        );
        assert!(pack.read_audio(&"0".repeat(64), &item.slot_id).is_err());
        assert!(
            pack.read_audio(&pack.manifest().package_sha256, "candidate_99")
                .is_err()
        );
        assert!(!pack.manifest().production_reachable);

        let approved = SystemInteractionCandidatePipeline::new(FakeRenderer)
            .execute(&score("anchor"), &score("candidate"))
            .expect("pipeline")
            .into_review_candidate()
            .expect("machine approved");
        let unauthorized = SystemInteractionProductionCellTargetV1 {
            event_id: SystemInteractionEventId::Confirm,
            style_id: "mechanical_tactile--balanced".to_owned(),
        };
        assert!(
            SystemInteractionCandidateReviewPackV1::build(unauthorized, vec![approved]).is_err()
        );
    }

    #[test]
    fn only_exact_positive_human_review_can_persist_a_nonproduction_candidate_asset() {
        let pack = review_pack();
        let mut rejected = positive_submission(&pack);
        rejected.causal_coherence = false;
        assert!(pack.accept_human_review(rejected).is_err());

        let mut stale = positive_submission(&pack);
        stale.candidate_wav_sha256 = "0".repeat(64);
        assert!(pack.accept_human_review(stale).is_err());

        let approved = pack
            .accept_human_review(positive_submission(&pack))
            .expect("human approved candidate");
        let writer = Arc::new(MemoryWriter::default());
        let service = SystemInteractionReviewedCandidateAssetService::new(
            writer.clone(),
            Arc::new(MemoryRegistrar),
            Arc::new(FixedClock),
        );
        let receipt = service.promote(approved).expect("reviewed project asset");
        assert_eq!(receipt.project_revision, 7);
        assert!(!receipt.production_ready);
        assert!(receipt.production_registry_update_required);
        assert_eq!(writer.writes.lock().expect("writer lock").len(), 1);
    }

    #[test]
    fn development_service_is_the_single_render_review_and_asset_entry() {
        let service = SystemInteractionCandidateDevelopmentService::new(
            SystemInteractionReviewedCandidateAssetService::new(
                Arc::new(MemoryWriter::default()),
                Arc::new(MemoryRegistrar),
                Arc::new(FixedClock),
            ),
        );
        let overview = service.overview();
        assert!(overview.available);
        assert!(overview.machine_preflight_required);
        assert!(overview.human_review_required);
        assert!(!overview.automatic_production_qualification);
        let manifest = service
            .prepare_review(
                include_str!(
                    "../../../tests/fixtures/sfx/system-interaction-event-score.anchor.v1.json"
                ),
                include_str!(
                    "../../../tests/fixtures/sfx/system-interaction-event-score.candidate.v1.json"
                ),
                production_target(),
            )
            .expect("prepared review");
        assert!(
            !service
                .read_review_audio(&manifest.package_sha256, &manifest.items[0].slot_id)
                .expect("review audio")
                .is_empty()
        );
        let pack = service
            .packs
            .lock()
            .expect("packs lock")
            .get(&manifest.package_sha256)
            .expect("stored pack")
            .clone();
        let receipt = service
            .submit_human_review(positive_submission(&pack))
            .expect("reviewed asset");
        assert!(!receipt.production_ready);

        let mut unsupported: serde_json::Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/sfx/system-interaction-event-score.candidate.v1.json"
        ))
        .expect("candidate value");
        unsupported["engine_render_function"] = serde_json::json!("render_future_event");
        assert!(
            service
                .prepare_review(
                    include_str!(
                        "../../../tests/fixtures/sfx/system-interaction-event-score.anchor.v1.json"
                    ),
                    &unsupported.to_string(),
                    production_target(),
                )
                .is_err()
        );
    }

    #[test]
    fn reviewed_asset_and_lineage_survive_restart_validation_as_one_closure() {
        let asset_id = AssetId::parse("550e8400-e29b-51d4-a716-446655440000").expect("asset id");
        let pack = review_pack();
        let approved = pack
            .accept_human_review(positive_submission(&pack))
            .expect("approved fixture");
        let media_sha256 = approved.candidate_wav_sha256.clone();
        let asset = ProjectAsset::new(
            asset_id.clone(),
            ProjectAssetKind::Generated,
            "generated/system-interaction/reviewed/clean--verified--aaaaaaaaaaaaaaaa.wav",
            media_sha256.clone(),
            RightsRecordId::parse("550e8400-e29b-51d4-a716-446655440001").expect("rights id"),
            2,
            24_000,
        )
        .expect("project asset");
        let lineage = SystemInteractionReviewedCandidateAssetLineageV1 {
            schema_version: "1.0.0".to_owned(),
            asset_id: asset_id.as_str().to_owned(),
            media_sha256,
            theme_id: approved.theme_id,
            anchor_event_id: approved.anchor_event_id,
            candidate_event_id: approved.candidate_event_id,
            anchor_score_sha256: approved.preflight_receipt.anchor_score_sha256.clone(),
            candidate_score_sha256: approved.candidate_score_sha256,
            engine_source_sha256: approved.engine_source_sha256,
            preflight_receipt_sha256: approved.preflight_receipt_sha256,
            review_pack_sha256: approved.review_pack_sha256,
            human_review_sha256: approved.human_review_sha256,
            production_target: approved.review_pack_manifest.production_target.clone(),
            anchor_score: approved.anchor_score,
            candidate_score: approved.candidate_score,
            preflight_receipt: approved.preflight_receipt,
            review_pack_manifest: approved.review_pack_manifest,
            human_review: approved.human_review,
            production_ready: false,
        };
        let mut document = ProjectDocument::empty(
            timbre_domain::ProjectId::parse("550e8400-e29b-41d4-a716-446655440000")
                .expect("project id"),
            "Reviewed asset project",
            "2026-08-23T00:00:00Z",
        )
        .expect("project document");
        assert!(
            upsert_system_interaction_reviewed_candidate_asset(
                &mut document,
                asset,
                lineage,
                "2026-08-23T00:00:01Z",
            )
            .expect("asset and lineage")
        );
        crate::ValidatedProjectDocument::new(document.clone()).expect("restart validation");

        let value = serde_json::to_value(
            document
                .extensions()
                .get(SYSTEM_INTERACTION_REVIEWED_ASSET_EXTENSION_KEY)
                .expect("reviewed extension"),
        )
        .expect("extension value");
        let mutations: Vec<fn(&mut serde_json::Value)> = vec![
            |value| {
                value
                    .as_object_mut()
                    .expect("lineage object")
                    .remove("anchorScoreSha256");
            },
            |value| value["productionReady"] = serde_json::json!(true),
            |value| {
                value["anchorScore"]["phases"][0]["material_motion"] =
                    serde_json::json!("drifted_anchor_motion")
            },
            |value| {
                value["candidateScore"]["phases"][0]["material_motion"] =
                    serde_json::json!("drifted_motion")
            },
            |value| {
                value["preflightReceipt"]["detected_onset_times_ms"] = serde_json::json!([0, 120])
            },
            |value| value["reviewPackManifest"]["productionReachable"] = serde_json::json!(true),
            |value| value["humanReview"]["notes"] = serde_json::json!("changed after review"),
            |value| {
                value["productionTarget"]["styleId"] =
                    serde_json::json!("mechanical_tactile--balanced")
            },
        ];
        for mutate in mutations {
            let mut tampered_document = document.clone();
            let mut tampered_value = value.clone();
            mutate(&mut tampered_value["assets"][asset_id.as_str()]);
            tampered_document
                .set_extension(
                    SYSTEM_INTERACTION_REVIEWED_ASSET_EXTENSION_KEY,
                    serde_json::from_value(tampered_value).expect("tampered extension value"),
                    "2026-08-23T00:00:02Z",
                )
                .expect("set tampered extension");
            assert!(crate::ValidatedProjectDocument::new(tampered_document).is_err());
        }
    }
}
