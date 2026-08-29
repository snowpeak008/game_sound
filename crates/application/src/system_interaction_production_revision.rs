use std::sync::Arc;

use serde::{Deserialize, Serialize};
use timbre_domain::AssetId;

use crate::{
    ProjectDocumentStorePort, SYSTEM_INTERACTION_PRODUCTION_CELL_REGISTRY_SHA256,
    SystemInteractionCandidatePipeline, SystemInteractionCandidatePipelineError,
    SystemInteractionManagedAssetReaderPort, SystemInteractionProductionCellSnapshotV1,
    SystemInteractionProductionCellTargetV1, SystemInteractionReviewedCandidateAssetLineageV1,
    VerifiedSystemInteractionCandidateRenderer, current_system_interaction_production_cell,
    system_interaction_reviewed_candidate_lineage,
};

const PROPOSAL_CONTRACT: &str = "timbre_system_interaction_production_registry_revision_v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemInteractionProductionRevisionOperation {
    ReplaceExactCell,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct SystemInteractionProductionRegistryRevisionContentV1 {
    contract: String,
    base_registry_sha256: String,
    operation: SystemInteractionProductionRevisionOperation,
    target: SystemInteractionProductionCellTargetV1,
    current_cell: SystemInteractionProductionCellSnapshotV1,
    reviewed_asset_id: String,
    reviewed_lineage: SystemInteractionReviewedCandidateAssetLineageV1,
    automatic_apply_allowed: bool,
    source_control_check_in_required: bool,
    theme_qualification_granted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionProductionRegistryRevisionProposalV1 {
    pub contract: String,
    pub proposal_id: String,
    pub proposal_sha256: String,
    pub base_registry_sha256: String,
    pub operation: SystemInteractionProductionRevisionOperation,
    pub target: SystemInteractionProductionCellTargetV1,
    pub current_cell: SystemInteractionProductionCellSnapshotV1,
    pub reviewed_asset_id: String,
    pub reviewed_lineage: SystemInteractionReviewedCandidateAssetLineageV1,
    pub automatic_apply_allowed: bool,
    pub source_control_check_in_required: bool,
    pub theme_qualification_granted: bool,
}

impl SystemInteractionProductionRegistryRevisionProposalV1 {
    pub(crate) fn validate_identity(&self) -> Result<(), SystemInteractionCandidatePipelineError> {
        if self.contract != PROPOSAL_CONTRACT
            || self.base_registry_sha256 != SYSTEM_INTERACTION_PRODUCTION_CELL_REGISTRY_SHA256
            || self.operation != SystemInteractionProductionRevisionOperation::ReplaceExactCell
            || self.automatic_apply_allowed
            || !self.source_control_check_in_required
            || self.theme_qualification_granted
            || self.current_cell.event_id != self.target.event_id
            || self.current_cell.style_id != self.target.style_id
            || self.reviewed_asset_id != self.reviewed_lineage.asset_id
            || self.reviewed_lineage.production_target != self.target
        {
            return Err(error("production revision proposal boundary is invalid"));
        }
        crate::validate_system_interaction_reviewed_candidate_lineage_identity(
            &self.reviewed_lineage,
        )
        .map_err(|source| error(source.to_string()))?;
        let content = SystemInteractionProductionRegistryRevisionContentV1 {
            contract: self.contract.clone(),
            base_registry_sha256: self.base_registry_sha256.clone(),
            operation: self.operation,
            target: self.target.clone(),
            current_cell: self.current_cell.clone(),
            reviewed_asset_id: self.reviewed_asset_id.clone(),
            reviewed_lineage: self.reviewed_lineage.clone(),
            automatic_apply_allowed: self.automatic_apply_allowed,
            source_control_check_in_required: self.source_control_check_in_required,
            theme_qualification_granted: self.theme_qualification_granted,
        };
        let expected_sha256 = crate::canonical_sha256(&content)
            .map_err(|source| error(format!("hash production revision proposal: {source}")))?;
        if self.proposal_sha256 != expected_sha256
            || self.proposal_id != format!("system_registry_revision_{}", &expected_sha256[..16])
        {
            return Err(error("production revision proposal identity drifted"));
        }
        Ok(())
    }
}

pub struct SystemInteractionProductionRevisionService {
    project_store: Arc<dyn ProjectDocumentStorePort>,
    asset_reader: Arc<dyn SystemInteractionManagedAssetReaderPort>,
    pipeline: SystemInteractionCandidatePipeline<VerifiedSystemInteractionCandidateRenderer>,
}

impl std::fmt::Debug for SystemInteractionProductionRevisionService {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SystemInteractionProductionRevisionService")
            .finish_non_exhaustive()
    }
}

impl SystemInteractionProductionRevisionService {
    #[must_use]
    pub fn new(
        project_store: Arc<dyn ProjectDocumentStorePort>,
        asset_reader: Arc<dyn SystemInteractionManagedAssetReaderPort>,
    ) -> Self {
        Self {
            project_store,
            asset_reader,
            pipeline: SystemInteractionCandidatePipeline::new(
                VerifiedSystemInteractionCandidateRenderer,
            ),
        }
    }

    /// Revalidates one durable reviewed candidate and builds a source-control-only cell revision.
    ///
    /// The returned proposal cannot mutate runtime authority. A checked-in registry revision and
    /// another full decode/render pass are required before the cell becomes production reachable.
    ///
    /// # Errors
    ///
    /// Returns an error for a stale registry, unknown asset, target drift, missing or changed WAV,
    /// evidence drift, renderer/source drift, or a no-op replacement.
    pub fn build_proposal(
        &self,
        reviewed_asset_id: &str,
        target: SystemInteractionProductionCellTargetV1,
        expected_base_registry_sha256: &str,
    ) -> Result<
        SystemInteractionProductionRegistryRevisionProposalV1,
        SystemInteractionCandidatePipelineError,
    > {
        if expected_base_registry_sha256 != SYSTEM_INTERACTION_PRODUCTION_CELL_REGISTRY_SHA256 {
            return Err(error("production registry base SHA-256 is stale"));
        }
        let asset_id = AssetId::parse(reviewed_asset_id)
            .map_err(|source| error(format!("reviewed asset id is invalid: {source}")))?;
        let snapshot = self
            .project_store
            .load()
            .map_err(|source| error(format!("load reviewed project document: {source}")))?;
        let document = snapshot.document();
        let asset = document
            .assets()
            .get(&asset_id)
            .ok_or_else(|| error("reviewed project asset is absent"))?;
        let lineage = system_interaction_reviewed_candidate_lineage(document, reviewed_asset_id)
            .map_err(|source| error(source.to_string()))?;
        if lineage.production_target != target || lineage.production_ready {
            return Err(error(
                "reviewed candidate is not bound to the requested nonproduction target",
            ));
        }
        let wav_bytes = self
            .asset_reader
            .read_verified(asset.relative_path(), &lineage.media_sha256)
            .map_err(|source| error(format!("read reviewed candidate WAV: {source}")))?;
        let outcome = self
            .pipeline
            .execute(&lineage.anchor_score, &lineage.candidate_score)?;
        if outcome.receipt() != &lineage.preflight_receipt {
            return Err(error(
                "re-executed candidate preflight drifted from durable evidence",
            ));
        }
        let approved = outcome.into_review_candidate()?;
        if approved.wav_bytes() != wav_bytes {
            return Err(error(
                "re-rendered candidate WAV drifted from durable managed audio",
            ));
        }
        let current_cell =
            current_system_interaction_production_cell(target.event_id, &target.style_id)
                .map_err(|source| error(source.to_string()))?;
        if current_cell.production_wav_sha256 == lineage.media_sha256 {
            return Err(error(
                "production registry revision would not change the exact target cell",
            ));
        }
        let content = SystemInteractionProductionRegistryRevisionContentV1 {
            contract: PROPOSAL_CONTRACT.to_owned(),
            base_registry_sha256: SYSTEM_INTERACTION_PRODUCTION_CELL_REGISTRY_SHA256.to_owned(),
            operation: SystemInteractionProductionRevisionOperation::ReplaceExactCell,
            target: target.clone(),
            current_cell: current_cell.clone(),
            reviewed_asset_id: reviewed_asset_id.to_owned(),
            reviewed_lineage: lineage.clone(),
            automatic_apply_allowed: false,
            source_control_check_in_required: true,
            theme_qualification_granted: false,
        };
        let proposal_sha256 = crate::canonical_sha256(&content)
            .map_err(|source| error(format!("hash production revision proposal: {source}")))?;
        Ok(SystemInteractionProductionRegistryRevisionProposalV1 {
            contract: content.contract,
            proposal_id: format!("system_registry_revision_{}", &proposal_sha256[..16]),
            proposal_sha256,
            base_registry_sha256: content.base_registry_sha256,
            operation: content.operation,
            target: content.target,
            current_cell: content.current_cell,
            reviewed_asset_id: content.reviewed_asset_id,
            reviewed_lineage: content.reviewed_lineage,
            automatic_apply_allowed: content.automatic_apply_allowed,
            source_control_check_in_required: content.source_control_check_in_required,
            theme_qualification_granted: content.theme_qualification_granted,
        })
    }
}

fn error(message: impl Into<String>) -> SystemInteractionCandidatePipelineError {
    SystemInteractionCandidatePipelineError::new(message)
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeMap, sync::Mutex};

    use timbre_domain::{ProjectDocument, ProjectId};

    use super::*;
    use crate::{
        ProjectDocumentStoreCasOutcome, ProjectDocumentStoreError, SystemInteractionAssetClockPort,
        SystemInteractionCandidateDecisionConfidence, SystemInteractionCandidateHumanReviewV1,
        SystemInteractionCandidateQualityTier, SystemInteractionCandidateReviewPackV1,
        SystemInteractionManagedAssetWriterPort, SystemInteractionProjectAssetRegistration,
        SystemInteractionReviewedCandidateAssetRegistrarPort,
        SystemInteractionReviewedCandidateAssetService, ValidatedProjectDocument,
        upsert_system_interaction_reviewed_candidate_asset,
    };

    #[derive(Debug)]
    struct MemoryProject {
        current: Mutex<ValidatedProjectDocument>,
    }

    impl MemoryProject {
        fn new() -> Arc<Self> {
            let document = ProjectDocument::empty(
                ProjectId::parse("550e8400-e29b-41d4-a716-446655440000").expect("project id"),
                "Production revision test",
                "2026-08-23T00:00:00Z",
            )
            .expect("document");
            Arc::new(Self {
                current: Mutex::new(
                    ValidatedProjectDocument::new(document).expect("validated document"),
                ),
            })
        }
    }

    impl ProjectDocumentStorePort for MemoryProject {
        fn load(&self) -> Result<ValidatedProjectDocument, ProjectDocumentStoreError> {
            Ok(self.current.lock().expect("project lock").clone())
        }

        fn compare_and_swap(
            &self,
            expected_revision: timbre_domain::ProjectRevision,
            document: &ValidatedProjectDocument,
        ) -> Result<ProjectDocumentStoreCasOutcome, ProjectDocumentStoreError> {
            let mut current = self.current.lock().expect("project lock");
            if current.revision() != expected_revision {
                return Ok(ProjectDocumentStoreCasOutcome::Conflict {
                    current: current.clone(),
                });
            }
            *current = document.clone();
            Ok(ProjectDocumentStoreCasOutcome::Applied {
                document: document.clone(),
            })
        }
    }

    impl SystemInteractionReviewedCandidateAssetRegistrarPort for MemoryProject {
        fn register_reviewed_candidate_asset(
            &self,
            asset: timbre_domain::ProjectAsset,
            lineage: SystemInteractionReviewedCandidateAssetLineageV1,
            saved_at: &str,
        ) -> Result<
            SystemInteractionProjectAssetRegistration,
            crate::SystemInteractionAssetPersistenceError,
        > {
            let mut current = self.current.lock().expect("project lock");
            let mut document = current.clone().into_document();
            let created = upsert_system_interaction_reviewed_candidate_asset(
                &mut document,
                asset,
                lineage,
                saved_at,
            )?;
            let validated = ValidatedProjectDocument::new(document).map_err(|source| {
                crate::SystemInteractionAssetPersistenceError::new(source.to_string())
            })?;
            let project_revision = validated.revision().get();
            *current = validated;
            Ok(SystemInteractionProjectAssetRegistration {
                created,
                project_revision,
            })
        }
    }

    #[derive(Debug, Default)]
    struct MemoryAssets {
        files: Mutex<BTreeMap<String, Vec<u8>>>,
    }

    impl SystemInteractionManagedAssetWriterPort for MemoryAssets {
        fn write_verified(
            &self,
            relative_path: &str,
            bytes: &[u8],
            expected_sha256: &str,
        ) -> Result<(), crate::SystemInteractionAssetPersistenceError> {
            if crate::music_arrangement::sha256_hex(bytes) != expected_sha256 {
                return Err(crate::SystemInteractionAssetPersistenceError::new(
                    "write hash mismatch",
                ));
            }
            self.files
                .lock()
                .expect("asset lock")
                .insert(relative_path.to_owned(), bytes.to_vec());
            Ok(())
        }
    }

    impl SystemInteractionManagedAssetReaderPort for MemoryAssets {
        fn read_verified(
            &self,
            relative_path: &str,
            expected_sha256: &str,
        ) -> Result<Vec<u8>, crate::SystemInteractionAssetPersistenceError> {
            let bytes = self
                .files
                .lock()
                .expect("asset lock")
                .get(relative_path)
                .cloned()
                .ok_or_else(|| {
                    crate::SystemInteractionAssetPersistenceError::new("asset missing")
                })?;
            if crate::music_arrangement::sha256_hex(&bytes) != expected_sha256 {
                return Err(crate::SystemInteractionAssetPersistenceError::new(
                    "read hash mismatch",
                ));
            }
            Ok(bytes)
        }
    }

    #[derive(Debug)]
    struct FixedClock;

    impl SystemInteractionAssetClockPort for FixedClock {
        fn now_rfc3339(&self) -> String {
            "2026-08-23T00:00:01Z".to_owned()
        }
    }

    fn target() -> SystemInteractionProductionCellTargetV1 {
        SystemInteractionProductionCellTargetV1 {
            event_id: crate::SystemInteractionEventId::Confirm,
            style_id: "crystal_tech--balanced".to_owned(),
        }
    }

    fn reseal_proposal(proposal: &mut SystemInteractionProductionRegistryRevisionProposalV1) {
        let content = SystemInteractionProductionRegistryRevisionContentV1 {
            contract: proposal.contract.clone(),
            base_registry_sha256: proposal.base_registry_sha256.clone(),
            operation: proposal.operation,
            target: proposal.target.clone(),
            current_cell: proposal.current_cell.clone(),
            reviewed_asset_id: proposal.reviewed_asset_id.clone(),
            reviewed_lineage: proposal.reviewed_lineage.clone(),
            automatic_apply_allowed: proposal.automatic_apply_allowed,
            source_control_check_in_required: proposal.source_control_check_in_required,
            theme_qualification_granted: proposal.theme_qualification_granted,
        };
        proposal.proposal_sha256 = crate::canonical_sha256(&content).expect("proposal hash");
        proposal.proposal_id = format!(
            "system_registry_revision_{}",
            &proposal.proposal_sha256[..16]
        );
    }

    fn persist_reviewed_candidate(
        project: Arc<MemoryProject>,
        assets: Arc<MemoryAssets>,
    ) -> String {
        let anchor = crate::SystemInteractionEventScoreV1::parse_json(include_str!(
            "../../../tests/fixtures/sfx/system-interaction-event-score.anchor.v1.json"
        ))
        .expect("anchor");
        let candidate = crate::SystemInteractionEventScoreV1::parse_json(include_str!(
            "../../../tests/fixtures/sfx/system-interaction-event-score.candidate.v1.json"
        ))
        .expect("candidate");
        let approved =
            SystemInteractionCandidatePipeline::new(VerifiedSystemInteractionCandidateRenderer)
                .execute(&anchor, &candidate)
                .expect("pipeline")
                .into_review_candidate()
                .expect("machine approved");
        let pack = SystemInteractionCandidateReviewPackV1::build(target(), vec![approved])
            .expect("review pack");
        let item = &pack.manifest().items[0];
        let human = SystemInteractionCandidateHumanReviewV1 {
            contract: "timbre_system_interaction_candidate_human_review_v1".to_owned(),
            review_id: "review_01".to_owned(),
            reviewer_id: "test_human_fixture".to_owned(),
            package_id: pack.manifest().package_id.clone(),
            package_sha256: pack.manifest().package_sha256.clone(),
            slot_id: item.slot_id.clone(),
            candidate_score_sha256: item.candidate_score_sha256.clone(),
            candidate_wav_sha256: item.candidate_wav_sha256.clone(),
            preflight_receipt_sha256: item.preflight_receipt_sha256.clone(),
            production_target: target(),
            event_clarity: true,
            causal_coherence: true,
            comfort: true,
            repetition_suitable: true,
            production_usable: true,
            theme_cohesive: true,
            quality_tier: SystemInteractionCandidateQualityTier::Solid,
            decision_confidence: SystemInteractionCandidateDecisionConfidence::High,
            notes: "test-only positive fixture; not human qualification evidence".to_owned(),
        };
        let candidate = pack.accept_human_review(human).expect("human fixture");
        SystemInteractionReviewedCandidateAssetService::new(assets, project, Arc::new(FixedClock))
            .promote(candidate)
            .expect("reviewed asset")
            .asset_id
    }

    #[test]
    fn proposal_revalidates_durable_audio_and_never_self_applies_or_qualifies_a_theme() {
        let project = MemoryProject::new();
        let assets = Arc::new(MemoryAssets::default());
        let asset_id = persist_reviewed_candidate(project.clone(), assets.clone());
        let service = SystemInteractionProductionRevisionService::new(project, assets);
        let proposal = service
            .build_proposal(
                &asset_id,
                target(),
                SYSTEM_INTERACTION_PRODUCTION_CELL_REGISTRY_SHA256,
            )
            .expect("revision proposal");
        assert_eq!(
            proposal.operation,
            SystemInteractionProductionRevisionOperation::ReplaceExactCell
        );
        assert!(!proposal.automatic_apply_allowed);
        assert!(proposal.source_control_check_in_required);
        assert!(!proposal.theme_qualification_granted);
        assert_eq!(proposal.reviewed_asset_id, asset_id);
        assert_ne!(
            proposal.current_cell.production_wav_sha256,
            proposal.reviewed_lineage.media_sha256
        );
        let compiled = crate::compile_system_interaction_production_registry_revision(&proposal)
            .expect("compiled registry revision");
        assert_eq!(
            compiled,
            crate::compile_system_interaction_production_registry_revision(&proposal)
                .expect("deterministic compiled registry")
        );
        let rendered = crate::system_interaction_template::render_system_interaction_score_cell_from_registry_json(
            &compiled,
            &proposal.target,
        )
        .expect("score-bound production render");
        assert_eq!(
            crate::music_arrangement::sha256_hex(&rendered),
            proposal.reviewed_lineage.media_sha256
        );
        for mutate in ["missing_lineage", "score_drift", "wav_drift"] {
            let mut registry: serde_json::Value =
                serde_json::from_str(&compiled).expect("compiled registry JSON");
            let cell = registry["cells"]
                .as_array_mut()
                .expect("cells")
                .iter_mut()
                .find(|cell| {
                    cell["event_id"] == proposal.target.event_id.as_str()
                        && cell["style_id"] == proposal.target.style_id
                })
                .expect("compiled target cell");
            match mutate {
                "missing_lineage" => cell["reviewed_lineage"] = serde_json::Value::Null,
                "score_drift" => {
                    cell["reviewed_lineage"]["candidateScore"]["phases"][0]["material_motion"] =
                        serde_json::json!("drifted_motion")
                }
                "wav_drift" => cell["production_wav_sha256"] = serde_json::json!("0".repeat(64)),
                _ => unreachable!(),
            }
            assert!(
                crate::system_interaction_template::render_system_interaction_score_cell_from_registry_json(
                    &registry.to_string(),
                    &proposal.target,
                )
                .is_err()
            );
        }

        let mut forged = proposal.clone();
        forged.automatic_apply_allowed = true;
        assert!(crate::compile_system_interaction_production_registry_revision(&forged).is_err());

        let mutations: Vec<fn(&mut SystemInteractionProductionRegistryRevisionProposalV1)> = vec![
            |value| {
                value.reviewed_lineage.anchor_score.phases[0].material_motion =
                    "drifted_anchor_motion".to_owned()
            },
            |value| {
                value.reviewed_lineage.candidate_score.phases[0].material_motion =
                    "drifted_motion".to_owned()
            },
            |value| {
                value
                    .reviewed_lineage
                    .preflight_receipt
                    .detected_onset_times_ms
                    .push(120)
            },
            |value| value.reviewed_lineage.human_review.notes = "changed after review".to_owned(),
            |value| value.theme_qualification_granted = true,
        ];
        for mutate in mutations {
            let mut forged = proposal.clone();
            mutate(&mut forged);
            reseal_proposal(&mut forged);
            assert!(
                crate::compile_system_interaction_production_registry_revision(&forged).is_err()
            );
        }
    }

    #[test]
    fn proposal_rejects_stale_registry_target_substitution_and_managed_wav_drift() {
        let project = MemoryProject::new();
        let assets = Arc::new(MemoryAssets::default());
        let asset_id = persist_reviewed_candidate(project.clone(), assets.clone());
        let service =
            SystemInteractionProductionRevisionService::new(project.clone(), assets.clone());
        assert!(
            service
                .build_proposal(&asset_id, target(), &"0".repeat(64))
                .is_err()
        );
        assert!(
            service
                .build_proposal(
                    "550e8400-e29b-51d4-a716-446655440099",
                    target(),
                    SYSTEM_INTERACTION_PRODUCTION_CELL_REGISTRY_SHA256,
                )
                .is_err()
        );
        let mut wrong_target = target();
        wrong_target.event_id = crate::SystemInteractionEventId::Error;
        assert!(
            service
                .build_proposal(
                    &asset_id,
                    wrong_target,
                    SYSTEM_INTERACTION_PRODUCTION_CELL_REGISTRY_SHA256,
                )
                .is_err()
        );
        let mut unauthorized_style = target();
        unauthorized_style.style_id = "mechanical_tactile--balanced".to_owned();
        assert!(
            service
                .build_proposal(
                    &asset_id,
                    unauthorized_style,
                    SYSTEM_INTERACTION_PRODUCTION_CELL_REGISTRY_SHA256,
                )
                .is_err()
        );
        let document = project.load().expect("project");
        let asset = document
            .assets()
            .values()
            .find(|asset| asset.asset_id().as_str() == asset_id)
            .expect("asset");
        assets
            .files
            .lock()
            .expect("asset lock")
            .insert(asset.relative_path().to_owned(), b"tampered".to_vec());
        assert!(
            service
                .build_proposal(
                    &asset_id,
                    target(),
                    SYSTEM_INTERACTION_PRODUCTION_CELL_REGISTRY_SHA256,
                )
                .is_err()
        );
    }
}
