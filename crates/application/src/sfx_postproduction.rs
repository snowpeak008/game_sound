use std::{
    collections::{BTreeMap, HashSet},
    fmt::{Display, Formatter},
    sync::{Arc, Mutex},
};

use serde::{Deserialize, Serialize};
use timbre_domain::{ExtensionValue, ProjectDocument};

use crate::{
    ProjectDocumentStoreCasOutcome, ProjectDocumentStorePort, SfxCandidateReviewService,
    SfxLayerRole, SfxManagedArtifactRefV1, SfxMasteringProfile, SfxProductionIntentV1,
    SfxProductionRequestV1, SfxReviewArtifactClosureV1, SfxReviewArtifactReaderPort,
    SfxReviewAudioPayloadV1, SfxReviewClock, SfxReviewedArtifactKind,
    SfxReviewedSourceProjectionV1, SfxReviewedSourcePurpose, ValidatedProjectDocument,
    canonical_sha256,
};

pub const SFX_POSTPRODUCTION_EXTENSION_KEY: &str = "timbre.sfx-postproduction";
pub const SFX_POSTPRODUCTION_SCHEMA_VERSION: &str = "1.0.0";
const POSTPRODUCTION_CAS_RETRY_LIMIT: usize = 8;
const MAX_LAYER_REQUESTS: usize = 4_096;
const MAX_COMPOSITIONS: usize = 1_024;
const MAX_COMPOSITION_REVISIONS: usize = 64;
const MAX_MASTERING_VARIANTS: usize = 8_192;
const MAX_PROMOTIONS: usize = 4_096;
const MAX_POSTPRODUCTION_EVENTS: usize = 8_192;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxLayerRequestCommandV1 {
    pub schema_version: String,
    pub operation_id: String,
    pub parent_request_id: String,
    pub candidate_fingerprint_sha256: String,
    pub source_artifact_kind: SfxReviewedArtifactKind,
    pub layer_role: SfxLayerRole,
    pub candidate_count: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxPostproductionSourceBindingV1 {
    pub request_id: String,
    pub request_fingerprint_sha256: String,
    pub intent_sha256: String,
    pub candidate_fingerprint_sha256: String,
    pub technical_assessment_sha256: String,
    pub human_review_sha256: String,
    pub purpose: SfxReviewedSourcePurpose,
    pub artifact_kind: SfxReviewedArtifactKind,
    pub artifact_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxLayerRequestPlanV1 {
    pub schema_version: String,
    pub operation_id: String,
    pub command_sha256: String,
    pub source: SfxPostproductionSourceBindingV1,
    pub request: SfxProductionRequestV1,
    pub created_at: String,
    pub plan_sha256: String,
    pub qualification_granted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxCompositionLayerCommandV1 {
    pub layer_id: String,
    pub request_id: String,
    pub candidate_fingerprint_sha256: String,
    pub artifact_kind: SfxReviewedArtifactKind,
    pub role: SfxLayerRole,
    pub gain_db_milli: i32,
    pub offset_frames: u64,
    pub trim_start_frames: u64,
    pub trim_end_frames: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxCompositionCommandV1 {
    pub schema_version: String,
    pub operation_id: String,
    pub composition_id: String,
    pub revision: u32,
    pub supersedes_composition_sha256: Option<String>,
    pub layers: Vec<SfxCompositionLayerCommandV1>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxRenderedArtifactV1 {
    pub relative_path: String,
    pub sha256: String,
    pub bytes: u64,
    pub frames: u64,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub sample_width_bits: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxResolvedCompositionLayerV1 {
    pub layer_id: String,
    pub role: SfxLayerRole,
    pub source: SfxPostproductionSourceBindingV1,
    pub source_artifact: SfxManagedArtifactRefV1,
    pub gain_db_milli: i32,
    pub offset_frames: u64,
    pub trim_start_frames: u64,
    pub trim_end_frames: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxCompositionRevisionV1 {
    pub schema_version: String,
    pub operation_id: String,
    pub command_sha256: String,
    pub composition_id: String,
    pub revision: u32,
    pub supersedes_composition_sha256: Option<String>,
    pub lineage_sha256: String,
    pub layers: Vec<SfxResolvedCompositionLayerV1>,
    pub rendered_artifact: SfxRenderedArtifactV1,
    pub created_at: String,
    pub composition_sha256: String,
    pub qualification_granted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SfxCompositionRenderInputV1 {
    pub composition_id: String,
    pub revision: u32,
    pub lineage_sha256: String,
    pub layers: Vec<SfxResolvedCompositionLayerV1>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum SfxMasteringVariantSourceCommandV1 {
    Reviewed {
        request_id: String,
        candidate_fingerprint_sha256: String,
        artifact_kind: SfxReviewedArtifactKind,
    },
    Composition {
        composition_id: String,
        revision: u32,
        composition_sha256: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxMasteringVariantCommandV1 {
    pub schema_version: String,
    pub operation_id: String,
    pub source: SfxMasteringVariantSourceCommandV1,
    pub profile: SfxMasteringProfile,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum SfxMasteringVariantSourceV1 {
    Reviewed {
        binding: SfxPostproductionSourceBindingV1,
        artifact: SfxManagedArtifactRefV1,
    },
    Composition {
        composition_id: String,
        revision: u32,
        composition_sha256: String,
        lineage_sha256: String,
        artifact: SfxRenderedArtifactV1,
    },
}

impl SfxMasteringVariantSourceV1 {
    fn source_sha256(&self) -> &str {
        match self {
            Self::Reviewed { artifact, .. } => &artifact.sha256,
            Self::Composition { artifact, .. } => &artifact.sha256,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SfxMasteringVariantInputV1 {
    pub operation_id: String,
    pub source: SfxMasteringVariantSourceV1,
    pub profile: SfxMasteringProfile,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxMasteringVariantV1 {
    pub schema_version: String,
    pub variant_id: String,
    pub operation_id: String,
    pub command_sha256: String,
    pub source: SfxMasteringVariantSourceV1,
    pub profile: SfxMasteringProfile,
    pub artifact_closure: SfxReviewArtifactClosureV1,
    pub lineage_sha256: String,
    pub created_at: String,
    pub variant_sha256: String,
    pub awaiting_human_promotion: bool,
    pub qualification_granted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxHumanPromotionSubmissionV1 {
    pub schema_version: String,
    pub promotion_id: String,
    pub revision: u32,
    pub reviewer_kind: String,
    pub reviewer_id: String,
    pub comparison_variant_ids: Vec<String>,
    pub comparison_set_sha256: String,
    pub selected_variant_id: String,
    pub notes: String,
    pub supersedes_promotion_sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxHumanPromotionRevisionV1 {
    pub submission: SfxHumanPromotionSubmissionV1,
    pub submission_sha256: String,
    pub lineage_sha256: String,
    pub created_at: String,
    pub promotion_sha256: String,
    pub disposition: String,
    pub qualification_granted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxMasteringComparisonSetV1 {
    pub schema_version: String,
    pub variant_ids: Vec<String>,
    pub lineage_sha256: String,
    pub comparison_set_sha256: String,
    pub human_promotion_required: bool,
    pub qualification_granted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SfxPromotionRecordV1 {
    revisions: Vec<SfxHumanPromotionRevisionV1>,
    current_promotion_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxPostproductionProjectionV1 {
    pub schema_version: String,
    pub layer_requests: Vec<SfxLayerRequestPlanV1>,
    pub compositions: Vec<SfxCompositionRevisionV1>,
    pub mastering_variants: Vec<SfxMasteringVariantV1>,
    pub promotions: Vec<SfxHumanPromotionRevisionV1>,
    pub qualification_granted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SfxPostproductionProcessorFailure {
    pub code: String,
    pub message: String,
}

impl Display for SfxPostproductionProcessorFailure {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for SfxPostproductionProcessorFailure {}

pub trait SfxCompositionRendererPort: Send + Sync {
    /// Renders immutable reviewed layers into a new PCM24/48 kHz artifact.
    fn render_composition(
        &self,
        input: &SfxCompositionRenderInputV1,
    ) -> Result<SfxRenderedArtifactV1, SfxPostproductionProcessorFailure>;
}

pub trait SfxReviewedSourceResolverPort: Send + Sync {
    fn resolve_reviewed_source(
        &self,
        request_id: &str,
        candidate_fingerprint_sha256: &str,
        artifact_kind: SfxReviewedArtifactKind,
        purpose: SfxReviewedSourcePurpose,
    ) -> Result<SfxReviewedSourceProjectionV1, crate::SfxCandidateReviewError>;
}

impl SfxReviewedSourceResolverPort for SfxCandidateReviewService {
    fn resolve_reviewed_source(
        &self,
        request_id: &str,
        candidate_fingerprint_sha256: &str,
        artifact_kind: SfxReviewedArtifactKind,
        purpose: SfxReviewedSourcePurpose,
    ) -> Result<SfxReviewedSourceProjectionV1, crate::SfxCandidateReviewError> {
        self.resolve_postproduction_source(
            request_id,
            candidate_fingerprint_sha256,
            artifact_kind,
            purpose,
        )
    }
}

pub trait SfxMasteringProcessorPort: Send + Sync {
    /// Applies one explicit typed mastering profile to an existing immutable source artifact.
    fn master_variant(
        &self,
        input: &SfxMasteringVariantInputV1,
    ) -> Result<SfxReviewArtifactClosureV1, SfxPostproductionProcessorFailure>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum SfxPostproductionEventKind {
    LayerRequestDerived,
    CompositionRendered,
    MasteringVariantCreated,
    HumanPromotionAppended,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SfxPostproductionEventV1 {
    event_id: String,
    sequence: u32,
    kind: SfxPostproductionEventKind,
    object_id: String,
    object_sha256: String,
    binding_sha256: String,
    created_at: String,
    previous_event_sha256: Option<String>,
    event_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SfxPostproductionExtensionV1 {
    schema_version: String,
    layer_requests: BTreeMap<String, SfxLayerRequestPlanV1>,
    compositions: BTreeMap<String, Vec<SfxCompositionRevisionV1>>,
    mastering_variants: BTreeMap<String, SfxMasteringVariantV1>,
    promotions: BTreeMap<String, SfxPromotionRecordV1>,
    events: Vec<SfxPostproductionEventV1>,
    event_count: u32,
    event_head_sha256: Option<String>,
    qualification_granted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SfxPostproductionErrorCode {
    ContractInvalid,
    SourceIneligible,
    Conflict,
    Tamper,
    Storage,
    Processor,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SfxPostproductionError {
    pub code: SfxPostproductionErrorCode,
    pub field: &'static str,
    pub message: String,
}

impl SfxPostproductionError {
    #[must_use]
    pub const fn stable_code(&self) -> &'static str {
        match self.code {
            SfxPostproductionErrorCode::ContractInvalid => "SFX_POSTPRODUCTION_CONTRACT_INVALID",
            SfxPostproductionErrorCode::SourceIneligible => "SFX_POSTPRODUCTION_SOURCE_INELIGIBLE",
            SfxPostproductionErrorCode::Conflict => "SFX_POSTPRODUCTION_CONFLICT",
            SfxPostproductionErrorCode::Tamper => "SFX_POSTPRODUCTION_TAMPER",
            SfxPostproductionErrorCode::Storage => "SFX_POSTPRODUCTION_STORAGE",
            SfxPostproductionErrorCode::Processor => "SFX_POSTPRODUCTION_PROCESSOR",
        }
    }
}

impl Display for SfxPostproductionError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.field, self.message)
    }
}

impl std::error::Error for SfxPostproductionError {}

#[derive(Clone)]
pub struct SfxPostproductionService {
    review: Arc<dyn SfxReviewedSourceResolverPort>,
    store: Arc<dyn ProjectDocumentStorePort>,
    clock: Arc<dyn SfxReviewClock>,
    composition_renderer: Option<Arc<dyn SfxCompositionRendererPort>>,
    mastering_processor: Option<Arc<dyn SfxMasteringProcessorPort>>,
    artifact_reader: Option<Arc<dyn SfxReviewArtifactReaderPort>>,
    processor_gate: Arc<Mutex<()>>,
}

impl std::fmt::Debug for SfxPostproductionService {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SfxPostproductionService")
            .finish_non_exhaustive()
    }
}

impl SfxPostproductionService {
    #[must_use]
    pub fn new(
        review: Arc<dyn SfxReviewedSourceResolverPort>,
        store: Arc<dyn ProjectDocumentStorePort>,
        clock: Arc<dyn SfxReviewClock>,
    ) -> Self {
        Self {
            review,
            store,
            clock,
            composition_renderer: None,
            mastering_processor: None,
            artifact_reader: None,
            processor_gate: Arc::new(Mutex::new(())),
        }
    }

    #[must_use]
    pub fn with_composition_renderer(
        mut self,
        renderer: Arc<dyn SfxCompositionRendererPort>,
    ) -> Self {
        self.composition_renderer = Some(renderer);
        self
    }

    #[must_use]
    pub fn with_mastering_processor(
        mut self,
        processor: Arc<dyn SfxMasteringProcessorPort>,
    ) -> Self {
        self.mastering_processor = Some(processor);
        self
    }

    /// Installs the bounded, path-safe reader used by the mastering comparison player.
    #[must_use]
    pub fn with_artifact_reader(mut self, reader: Arc<dyn SfxReviewArtifactReaderPort>) -> Self {
        self.artifact_reader = Some(reader);
        self
    }

    /// Derives and durably records one provider-neutral `isolated_layer` request.
    ///
    /// The source review is resolved from Batch 3 on every attempt. This operation only plans a
    /// child production request; provider admission remains owned by `SfxProductionEntryService`
    /// and therefore stays blocked while the route is diagnostic-only.
    ///
    /// # Errors
    ///
    /// Returns a strict contract, source eligibility, CAS, or storage error.
    pub fn derive_layer_request(
        &self,
        command: SfxLayerRequestCommandV1,
    ) -> Result<SfxLayerRequestPlanV1, SfxPostproductionError> {
        validate_layer_request_command(&command)?;
        let command_sha256 = postproduction_hash(&command, "command")?;
        let source = self
            .review
            .resolve_reviewed_source(
                &command.parent_request_id,
                &command.candidate_fingerprint_sha256,
                command.source_artifact_kind,
                SfxReviewedSourcePurpose::Layer,
            )
            .map_err(|error| {
                postproduction_error(
                    SfxPostproductionErrorCode::SourceIneligible,
                    "source",
                    format!("{}: {error}", error.stable_code()),
                )
            })?;
        if !source.intent.layer_roles.contains(&command.layer_role) {
            return Err(postproduction_error(
                SfxPostproductionErrorCode::ContractInvalid,
                "layerRole",
                "requested layer role is not declared by the authoritative parent intent",
            ));
        }
        let created_at = self.clock.now_rfc3339();
        validate_timestamp(&created_at)?;
        let plan = build_layer_request_plan(&command, &command_sha256, &source, &created_at)?;

        let mut current = self.store.load().map_err(storage_error)?;
        for _ in 0..POSTPRODUCTION_CAS_RETRY_LIMIT {
            let mut extension = extension_or_new(current.document())?;
            if let Some(existing) = extension.layer_requests.get(&command.operation_id) {
                if existing.command_sha256 == command_sha256 {
                    return Ok(existing.clone());
                }
                return Err(postproduction_error(
                    SfxPostproductionErrorCode::Conflict,
                    "operationId",
                    "operation id is already bound to different canonical command bytes",
                ));
            }
            extension
                .layer_requests
                .insert(command.operation_id.clone(), plan.clone());
            append_event(
                &mut extension,
                SfxPostproductionEventKind::LayerRequestDerived,
                &command.operation_id,
                &plan.plan_sha256,
                &plan.source.human_review_sha256,
                &created_at,
            )?;
            let expected = current.revision();
            let mut document = current.document().clone();
            set_extension(&mut document, &extension, &created_at)?;
            match self
                .store
                .compare_and_swap(
                    expected,
                    &ValidatedProjectDocument::new(document).map_err(storage_error)?,
                )
                .map_err(storage_error)?
            {
                ProjectDocumentStoreCasOutcome::Applied { .. } => return Ok(plan),
                ProjectDocumentStoreCasOutcome::Conflict { current: latest } => current = latest,
            }
        }
        Err(postproduction_error(
            SfxPostproductionErrorCode::Conflict,
            "projectRevision",
            "post-production mutation conflicted after the bounded CAS retry budget",
        ))
    }

    /// Lists immutable derived layer requests. It does not expose provider runtime controls.
    ///
    /// # Errors
    ///
    /// Returns a strict extension or storage error.
    pub fn list_layer_requests(
        &self,
    ) -> Result<Vec<SfxLayerRequestPlanV1>, SfxPostproductionError> {
        let current = self.store.load().map_err(storage_error)?;
        let extension = extension_or_new(current.document())?;
        Ok(extension.layer_requests.into_values().collect())
    }

    /// Renders a new immutable composition revision from 1..=16 currently reviewed layer sources.
    ///
    /// # Errors
    ///
    /// Returns a strict source, lineage, processor, CAS, or persistence error. Inputs are never
    /// modified and a revision cannot overwrite its predecessor.
    pub fn create_composition(
        &self,
        command: SfxCompositionCommandV1,
    ) -> Result<SfxCompositionRevisionV1, SfxPostproductionError> {
        validate_composition_command(&command)?;
        let command_sha256 = postproduction_hash(&command, "composition command")?;
        let _processor_guard = self.processor_gate.lock().map_err(|_| {
            postproduction_error(
                SfxPostproductionErrorCode::Processor,
                "processor",
                "post-production processor gate is poisoned",
            )
        })?;
        let processor = self.composition_renderer.as_ref().ok_or_else(|| {
            postproduction_error(
                SfxPostproductionErrorCode::Processor,
                "processor",
                "no offline post-production processor is configured",
            )
        })?;
        let current_before_processing = self.store.load().map_err(storage_error)?;
        let extension_before_processing = extension_or_new(current_before_processing.document())?;
        if let Some(existing) = extension_before_processing
            .compositions
            .values()
            .flatten()
            .find(|existing| existing.operation_id == command.operation_id)
        {
            if existing.command_sha256 == command_sha256 {
                return Ok(existing.clone());
            }
            return Err(postproduction_error(
                SfxPostproductionErrorCode::Conflict,
                "operationId",
                "composition operation id is already bound to different command bytes",
            ));
        }
        let mut resolved_layers = Vec::with_capacity(command.layers.len());
        let mut lineage = None;
        for layer in &command.layers {
            let source = self
                .review
                .resolve_reviewed_source(
                    &layer.request_id,
                    &layer.candidate_fingerprint_sha256,
                    layer.artifact_kind,
                    SfxReviewedSourcePurpose::Layer,
                )
                .map_err(|error| {
                    postproduction_error(
                        SfxPostproductionErrorCode::SourceIneligible,
                        "layers",
                        format!("{}: {error}", error.stable_code()),
                    )
                })?;
            if !source.intent.layer_roles.contains(&layer.role) {
                return Err(postproduction_error(
                    SfxPostproductionErrorCode::ContractInvalid,
                    "layers.role",
                    "layer role is not declared by its authoritative source intent",
                ));
            }
            let source_lineage = root_lineage_for_source(&extension_before_processing, &source)?;
            if lineage
                .as_ref()
                .is_some_and(|value: &String| value != &source_lineage)
            {
                return Err(postproduction_error(
                    SfxPostproductionErrorCode::ContractInvalid,
                    "layers",
                    "all composition layers must share one authoritative intent lineage",
                ));
            }
            lineage = Some(source_lineage);
            resolved_layers.push(SfxResolvedCompositionLayerV1 {
                layer_id: layer.layer_id.clone(),
                role: layer.role,
                source: source_binding(&source),
                source_artifact: source.artifact,
                gain_db_milli: layer.gain_db_milli,
                offset_frames: layer.offset_frames,
                trim_start_frames: layer.trim_start_frames,
                trim_end_frames: layer.trim_end_frames,
            });
        }
        let lineage_sha256 = lineage.expect("validated non-empty layers");
        let render_input = SfxCompositionRenderInputV1 {
            composition_id: command.composition_id.clone(),
            revision: command.revision,
            lineage_sha256: lineage_sha256.clone(),
            layers: resolved_layers.clone(),
        };
        let rendered_artifact = processor
            .render_composition(&render_input)
            .map_err(|error| {
                postproduction_error(
                    SfxPostproductionErrorCode::Processor,
                    "processor",
                    error.to_string(),
                )
            })?;
        validate_rendered_artifact(&rendered_artifact)?;
        if resolved_layers
            .iter()
            .any(|layer| layer.source.artifact_sha256 == rendered_artifact.sha256)
        {
            return Err(postproduction_error(
                SfxPostproductionErrorCode::Tamper,
                "renderedArtifact.sha256",
                "composition output must be a new artifact and cannot alias an input hash",
            ));
        }
        let created_at = self.clock.now_rfc3339();
        validate_timestamp(&created_at)?;
        let mut record = SfxCompositionRevisionV1 {
            schema_version: SFX_POSTPRODUCTION_SCHEMA_VERSION.to_owned(),
            operation_id: command.operation_id.clone(),
            command_sha256,
            composition_id: command.composition_id.clone(),
            revision: command.revision,
            supersedes_composition_sha256: command.supersedes_composition_sha256.clone(),
            lineage_sha256,
            layers: resolved_layers,
            rendered_artifact,
            created_at: created_at.clone(),
            composition_sha256: zero_sha256(),
            qualification_granted: false,
        };
        record.composition_sha256 = composition_revision_sha256(&record)?;
        validate_composition_revision(&record)?;
        let binding_sha256 = composition_binding_sha256(&record.layers)?;

        let mut current = current_before_processing;
        for _ in 0..POSTPRODUCTION_CAS_RETRY_LIMIT {
            let mut extension = extension_or_new(current.document())?;
            if let Some(existing) = extension
                .compositions
                .values()
                .flatten()
                .find(|existing| existing.operation_id == command.operation_id)
            {
                if existing.command_sha256 == record.command_sha256 {
                    return Ok(existing.clone());
                }
                return Err(postproduction_error(
                    SfxPostproductionErrorCode::Conflict,
                    "operationId",
                    "composition operation id is already bound to different command bytes",
                ));
            }
            validate_composition_append(&extension, &record)?;
            extension
                .compositions
                .entry(record.composition_id.clone())
                .or_default()
                .push(record.clone());
            append_event(
                &mut extension,
                SfxPostproductionEventKind::CompositionRendered,
                &composition_event_object_id(&record.composition_id, record.revision),
                &record.composition_sha256,
                &binding_sha256,
                &created_at,
            )?;
            let expected = current.revision();
            let mut document = current.document().clone();
            set_extension(&mut document, &extension, &created_at)?;
            match self
                .store
                .compare_and_swap(
                    expected,
                    &ValidatedProjectDocument::new(document).map_err(storage_error)?,
                )
                .map_err(storage_error)?
            {
                ProjectDocumentStoreCasOutcome::Applied { .. } => return Ok(record),
                ProjectDocumentStoreCasOutcome::Conflict { current: latest } => current = latest,
            }
        }
        Err(postproduction_error(
            SfxPostproductionErrorCode::Conflict,
            "projectRevision",
            "composition mutation conflicted after the bounded CAS retry budget",
        ))
    }

    /// Creates a typed mastering variant while retaining the immutable source artifact.
    ///
    /// # Errors
    ///
    /// Returns a strict source, profile, processor, CAS, or persistence error.
    pub fn create_mastering_variant(
        &self,
        command: SfxMasteringVariantCommandV1,
    ) -> Result<SfxMasteringVariantV1, SfxPostproductionError> {
        validate_mastering_variant_command(&command)?;
        let command_sha256 = postproduction_hash(&command, "mastering command")?;
        let _processor_guard = self.processor_gate.lock().map_err(|_| {
            postproduction_error(
                SfxPostproductionErrorCode::Processor,
                "processor",
                "post-production processor gate is poisoned",
            )
        })?;
        let processor = self.mastering_processor.as_ref().ok_or_else(|| {
            postproduction_error(
                SfxPostproductionErrorCode::Processor,
                "processor",
                "no offline post-production processor is configured",
            )
        })?;
        let current_before_processing = self.store.load().map_err(storage_error)?;
        let extension_before_processing = extension_or_new(current_before_processing.document())?;
        if let Some(existing) = extension_before_processing
            .mastering_variants
            .values()
            .find(|existing| existing.operation_id == command.operation_id)
        {
            if existing.command_sha256 == command_sha256 {
                return Ok(existing.clone());
            }
            return Err(postproduction_error(
                SfxPostproductionErrorCode::Conflict,
                "operationId",
                "mastering operation id is already bound to different command bytes",
            ));
        }
        let source =
            resolve_mastering_source(self, current_before_processing.document(), &command)?;
        let source_lineage_sha256 = mastering_source_lineage_sha256(&source)?;
        if let Some(existing) = extension_before_processing
            .mastering_variants
            .values()
            .find(|item| {
                mastering_variant_matches_identity(item, &source_lineage_sha256, command.profile)
            })
        {
            return Ok(existing.clone());
        }
        let input = SfxMasteringVariantInputV1 {
            operation_id: command.operation_id.clone(),
            source: source.clone(),
            profile: command.profile,
        };
        let closure = processor.master_variant(&input).map_err(|error| {
            postproduction_error(
                SfxPostproductionErrorCode::Processor,
                "processor",
                error.to_string(),
            )
        })?;
        validate_mastering_closure(&closure, source.source_sha256(), command.profile)?;
        let created_at = self.clock.now_rfc3339();
        validate_timestamp(&created_at)?;
        let variant_id = format!("sfx-mastering-{}", &command_sha256[..24]);
        let mut variant = SfxMasteringVariantV1 {
            schema_version: SFX_POSTPRODUCTION_SCHEMA_VERSION.to_owned(),
            variant_id: variant_id.clone(),
            operation_id: command.operation_id.clone(),
            command_sha256,
            lineage_sha256: source_lineage_sha256,
            source,
            profile: command.profile,
            artifact_closure: closure,
            created_at: created_at.clone(),
            variant_sha256: zero_sha256(),
            awaiting_human_promotion: true,
            qualification_granted: false,
        };
        variant.variant_sha256 = mastering_variant_sha256(&variant)?;
        validate_mastering_variant(&variant)?;

        let mut current = current_before_processing;
        for _ in 0..POSTPRODUCTION_CAS_RETRY_LIMIT {
            let mut extension = extension_or_new(current.document())?;
            if let Some(existing) = extension.mastering_variants.values().find(|item| {
                item.operation_id == command.operation_id
                    || mastering_variant_matches_identity(
                        item,
                        &variant.lineage_sha256,
                        variant.profile,
                    )
            }) {
                if existing.command_sha256 == variant.command_sha256
                    || mastering_variant_matches_identity(
                        existing,
                        &variant.lineage_sha256,
                        variant.profile,
                    )
                {
                    return Ok(existing.clone());
                }
                return Err(postproduction_error(
                    SfxPostproductionErrorCode::Conflict,
                    "operationId",
                    "mastering operation conflicts with an existing immutable variant",
                ));
            }
            extension
                .mastering_variants
                .insert(variant_id.clone(), variant.clone());
            append_event(
                &mut extension,
                SfxPostproductionEventKind::MasteringVariantCreated,
                &variant_id,
                &variant.variant_sha256,
                variant.source.source_sha256(),
                &created_at,
            )?;
            let expected = current.revision();
            let mut document = current.document().clone();
            set_extension(&mut document, &extension, &created_at)?;
            match self
                .store
                .compare_and_swap(
                    expected,
                    &ValidatedProjectDocument::new(document).map_err(storage_error)?,
                )
                .map_err(storage_error)?
            {
                ProjectDocumentStoreCasOutcome::Applied { .. } => return Ok(variant),
                ProjectDocumentStoreCasOutcome::Conflict { current: latest } => current = latest,
            }
        }
        Err(postproduction_error(
            SfxPostproductionErrorCode::Conflict,
            "projectRevision",
            "mastering variant mutation conflicted after the bounded CAS retry budget",
        ))
    }

    /// Appends a human-only selection over a frozen set of comparable mastering variants.
    ///
    /// # Errors
    ///
    /// Returns a strict identity, comparison-set, stale parent, CAS, or persistence error.
    pub fn submit_human_promotion(
        &self,
        submission: SfxHumanPromotionSubmissionV1,
    ) -> Result<SfxHumanPromotionRevisionV1, SfxPostproductionError> {
        validate_promotion_submission_shape(&submission)?;
        let submission_sha256 = postproduction_hash(&submission, "promotion submission")?;
        let created_at = self.clock.now_rfc3339();
        validate_timestamp(&created_at)?;
        let mut current = self.store.load().map_err(storage_error)?;
        for _ in 0..POSTPRODUCTION_CAS_RETRY_LIMIT {
            let mut extension = extension_or_new(current.document())?;
            let (lineage_sha256, comparison_set_sha256) =
                validate_comparison_set(&extension, &submission.comparison_variant_ids)?;
            if comparison_set_sha256 != submission.comparison_set_sha256 {
                return Err(postproduction_error(
                    SfxPostproductionErrorCode::Tamper,
                    "comparisonSetSha256",
                    "promotion comparison set hash does not match current immutable variants",
                ));
            }
            if !submission
                .comparison_variant_ids
                .contains(&submission.selected_variant_id)
            {
                return Err(postproduction_error(
                    SfxPostproductionErrorCode::ContractInvalid,
                    "selectedVariantId",
                    "selected variant must belong to the frozen comparison set",
                ));
            }
            let existing = extension.promotions.get(&submission.promotion_id);
            if let Some(replay) = existing.and_then(|record| {
                record
                    .revisions
                    .iter()
                    .find(|revision| revision.submission_sha256 == submission_sha256)
            }) {
                return Ok(replay.clone());
            }
            validate_promotion_parent(existing, &submission)?;
            let mut revision = SfxHumanPromotionRevisionV1 {
                submission: submission.clone(),
                submission_sha256: submission_sha256.clone(),
                lineage_sha256,
                created_at: created_at.clone(),
                promotion_sha256: zero_sha256(),
                disposition: "source_development_selection".to_owned(),
                qualification_granted: false,
            };
            revision.promotion_sha256 = human_promotion_revision_sha256(&revision)?;
            validate_human_promotion_revision(&revision)?;
            let record = extension
                .promotions
                .entry(submission.promotion_id.clone())
                .or_insert_with(|| SfxPromotionRecordV1 {
                    revisions: Vec::new(),
                    current_promotion_sha256: String::new(),
                });
            record.revisions.push(revision.clone());
            record.current_promotion_sha256 = revision.promotion_sha256.clone();
            append_event(
                &mut extension,
                SfxPostproductionEventKind::HumanPromotionAppended,
                &promotion_event_object_id(&submission.promotion_id, submission.revision),
                &revision.promotion_sha256,
                &submission.comparison_set_sha256,
                &created_at,
            )?;
            let expected = current.revision();
            let mut document = current.document().clone();
            set_extension(&mut document, &extension, &created_at)?;
            match self
                .store
                .compare_and_swap(
                    expected,
                    &ValidatedProjectDocument::new(document).map_err(storage_error)?,
                )
                .map_err(storage_error)?
            {
                ProjectDocumentStoreCasOutcome::Applied { .. } => return Ok(revision),
                ProjectDocumentStoreCasOutcome::Conflict { current: latest } => current = latest,
            }
        }
        Err(postproduction_error(
            SfxPostproductionErrorCode::Conflict,
            "projectRevision",
            "human promotion conflicted after the bounded CAS retry budget",
        ))
    }

    /// Freezes the canonical hash a human promotion submission must echo.
    ///
    /// # Errors
    ///
    /// Returns an error for an unknown, duplicate, undersized, oversized, or cross-lineage set.
    pub fn build_mastering_comparison_set(
        &self,
        variant_ids: Vec<String>,
    ) -> Result<SfxMasteringComparisonSetV1, SfxPostproductionError> {
        if variant_ids.len() < 2 || variant_ids.len() > 16 {
            return Err(postproduction_error(
                SfxPostproductionErrorCode::ContractInvalid,
                "variantIds",
                "comparison set must contain 2..=16 mastering variants",
            ));
        }
        let mut unique = HashSet::new();
        for id in &variant_ids {
            validate_id("variantIds", id)?;
            if !unique.insert(id) {
                return Err(postproduction_error(
                    SfxPostproductionErrorCode::ContractInvalid,
                    "variantIds",
                    "comparison set variant ids must be unique",
                ));
            }
        }
        let current = self.store.load().map_err(storage_error)?;
        let extension = extension_or_new(current.document())?;
        let (lineage_sha256, comparison_set_sha256) =
            validate_comparison_set(&extension, &variant_ids)?;
        Ok(SfxMasteringComparisonSetV1 {
            schema_version: SFX_POSTPRODUCTION_SCHEMA_VERSION.to_owned(),
            variant_ids,
            lineage_sha256,
            comparison_set_sha256,
            human_promotion_required: true,
            qualification_granted: false,
        })
    }

    /// Returns the provider-neutral durable post-production projection.
    ///
    /// # Errors
    ///
    /// Returns a strict extension or storage error.
    pub fn get_projection(&self) -> Result<SfxPostproductionProjectionV1, SfxPostproductionError> {
        let current = self.store.load().map_err(storage_error)?;
        let extension = extension_or_new(current.document())?;
        Ok(SfxPostproductionProjectionV1 {
            schema_version: SFX_POSTPRODUCTION_SCHEMA_VERSION.to_owned(),
            layer_requests: extension.layer_requests.into_values().collect(),
            compositions: extension.compositions.into_values().flatten().collect(),
            mastering_variants: extension.mastering_variants.into_values().collect(),
            promotions: extension
                .promotions
                .into_values()
                .flat_map(|record| record.revisions)
                .collect(),
            qualification_granted: false,
        })
    }

    /// Reads one persisted mastering variant through its immutable hash-bound artifact reference.
    /// Absolute filesystem paths are never accepted from or returned to IPC callers.
    ///
    /// # Errors
    ///
    /// Returns a strict ID, state, path, size, I/O, or hash failure.
    pub fn read_mastering_variant_audio(
        &self,
        variant_id: &str,
    ) -> Result<SfxReviewAudioPayloadV1, SfxPostproductionError> {
        validate_id("variantId", variant_id)?;
        let reader = self.artifact_reader.as_ref().ok_or_else(|| {
            postproduction_error(
                SfxPostproductionErrorCode::Processor,
                "artifactReader",
                "verified post-production audio reading is not configured",
            )
        })?;
        let current = self.store.load().map_err(storage_error)?;
        let extension = extension_or_new(current.document())?;
        let variant = extension
            .mastering_variants
            .get(variant_id)
            .ok_or_else(|| {
                postproduction_error(
                    SfxPostproductionErrorCode::ContractInvalid,
                    "variantId",
                    "mastering variant does not exist",
                )
            })?;
        let artifact = SfxManagedArtifactRefV1 {
            relative_path: variant.artifact_closure.mastered.relative_path.clone(),
            sha256: variant.artifact_closure.mastered.sha256.clone(),
        };
        let bytes = reader
            .read_verified(&artifact, 64 * 1024 * 1024)
            .map_err(|error| {
                postproduction_error(
                    SfxPostproductionErrorCode::Processor,
                    "artifact",
                    format!("{}: {}", error.code, error.message),
                )
            })?;
        if u64::try_from(bytes.len()).ok() != Some(variant.artifact_closure.mastered.bytes) {
            return Err(postproduction_error(
                SfxPostproductionErrorCode::Tamper,
                "artifact.bytes",
                "mastering variant byte count no longer matches its durable closure",
            ));
        }
        Ok(SfxReviewAudioPayloadV1 {
            token: format!("sfx-mastering-variant:{variant_id}"),
            mime_type: "audio/wav".to_owned(),
            sha256: artifact.sha256,
            bytes,
        })
    }
}

fn build_layer_request_plan(
    command: &SfxLayerRequestCommandV1,
    command_sha256: &str,
    source: &SfxReviewedSourceProjectionV1,
    created_at: &str,
) -> Result<SfxLayerRequestPlanV1, SfxPostproductionError> {
    let mut intent: SfxProductionIntentV1 = source.intent.clone();
    intent.use_case = crate::SfxUseCase::IsolatedLayer;
    intent.layer_roles = vec![command.layer_role];
    intent.human_review_required = true;
    intent.intent_id = format!("sfx-layer-intent-{}", &command_sha256[..16]);
    intent.validate().map_err(|error| {
        postproduction_error(
            SfxPostproductionErrorCode::ContractInvalid,
            "intent",
            error.to_string(),
        )
    })?;
    let request = SfxProductionRequestV1 {
        schema_version: crate::SFX_PRODUCTION_SCHEMA_VERSION.to_owned(),
        request_id: format!("sfx-layer-request-{}", &command_sha256[..16]),
        workflow_id: None,
        candidate_count: command.candidate_count,
        intent,
    };
    request.validate().map_err(|error| {
        postproduction_error(
            SfxPostproductionErrorCode::ContractInvalid,
            "request",
            error.to_string(),
        )
    })?;
    let source_binding = SfxPostproductionSourceBindingV1 {
        request_id: source.request_id.clone(),
        request_fingerprint_sha256: source.request_fingerprint_sha256.clone(),
        intent_sha256: source.intent_sha256.clone(),
        candidate_fingerprint_sha256: source.candidate_fingerprint_sha256.clone(),
        technical_assessment_sha256: source.technical_assessment_sha256.clone(),
        human_review_sha256: source.human_review_sha256.clone(),
        purpose: source.purpose,
        artifact_kind: source.artifact_kind,
        artifact_sha256: source.artifact.sha256.clone(),
    };
    let mut plan = SfxLayerRequestPlanV1 {
        schema_version: SFX_POSTPRODUCTION_SCHEMA_VERSION.to_owned(),
        operation_id: command.operation_id.clone(),
        command_sha256: command_sha256.to_owned(),
        source: source_binding,
        request,
        created_at: created_at.to_owned(),
        plan_sha256: zero_sha256(),
        qualification_granted: false,
    };
    plan.plan_sha256 = layer_request_plan_sha256(&plan)?;
    validate_layer_request_plan(&plan)?;
    Ok(plan)
}

fn validate_layer_request_command(
    command: &SfxLayerRequestCommandV1,
) -> Result<(), SfxPostproductionError> {
    if command.schema_version != SFX_POSTPRODUCTION_SCHEMA_VERSION {
        return Err(postproduction_error(
            SfxPostproductionErrorCode::ContractInvalid,
            "schemaVersion",
            "unsupported layer request command schema version",
        ));
    }
    validate_id("operationId", &command.operation_id)?;
    validate_id("parentRequestId", &command.parent_request_id)?;
    validate_sha256(
        "candidateFingerprintSha256",
        &command.candidate_fingerprint_sha256,
    )?;
    if !(crate::SFX_PRODUCTION_MIN_CANDIDATES..=crate::SFX_PRODUCTION_MAX_CANDIDATES)
        .contains(&command.candidate_count)
    {
        return Err(postproduction_error(
            SfxPostproductionErrorCode::ContractInvalid,
            "candidateCount",
            "layer candidate count must remain inside the frozen 2..=8 budget",
        ));
    }
    Ok(())
}

fn validate_layer_request_plan(plan: &SfxLayerRequestPlanV1) -> Result<(), SfxPostproductionError> {
    if plan.schema_version != SFX_POSTPRODUCTION_SCHEMA_VERSION
        || plan.qualification_granted
        || plan.source.purpose != SfxReviewedSourcePurpose::Layer
        || plan.request.intent.use_case != crate::SfxUseCase::IsolatedLayer
        || plan.request.intent.layer_roles.len() != 1
        || !plan.request.intent.human_review_required
    {
        return Err(postproduction_error(
            SfxPostproductionErrorCode::ContractInvalid,
            "layerRequest",
            "derived layer request invariants are invalid",
        ));
    }
    validate_id("operationId", &plan.operation_id)?;
    validate_sha256("commandSha256", &plan.command_sha256)?;
    validate_source_binding(&plan.source)?;
    validate_timestamp(&plan.created_at)?;
    plan.request.validate().map_err(|error| {
        postproduction_error(
            SfxPostproductionErrorCode::ContractInvalid,
            "request",
            error.to_string(),
        )
    })?;
    validate_sha256("planSha256", &plan.plan_sha256)?;
    if plan.plan_sha256 != layer_request_plan_sha256(plan)? {
        return Err(postproduction_error(
            SfxPostproductionErrorCode::Tamper,
            "planSha256",
            "layer request canonical hash does not match its bytes",
        ));
    }
    Ok(())
}

fn validate_source_binding(
    source: &SfxPostproductionSourceBindingV1,
) -> Result<(), SfxPostproductionError> {
    validate_id("source.requestId", &source.request_id)?;
    for (field, value) in [
        (
            "source.requestFingerprintSha256",
            &source.request_fingerprint_sha256,
        ),
        ("source.intentSha256", &source.intent_sha256),
        (
            "source.candidateFingerprintSha256",
            &source.candidate_fingerprint_sha256,
        ),
        (
            "source.technicalAssessmentSha256",
            &source.technical_assessment_sha256,
        ),
        ("source.humanReviewSha256", &source.human_review_sha256),
        ("source.artifactSha256", &source.artifact_sha256),
    ] {
        validate_sha256(field, value)?;
    }
    Ok(())
}

fn source_binding(source: &SfxReviewedSourceProjectionV1) -> SfxPostproductionSourceBindingV1 {
    SfxPostproductionSourceBindingV1 {
        request_id: source.request_id.clone(),
        request_fingerprint_sha256: source.request_fingerprint_sha256.clone(),
        intent_sha256: source.intent_sha256.clone(),
        candidate_fingerprint_sha256: source.candidate_fingerprint_sha256.clone(),
        technical_assessment_sha256: source.technical_assessment_sha256.clone(),
        human_review_sha256: source.human_review_sha256.clone(),
        purpose: source.purpose,
        artifact_kind: source.artifact_kind,
        artifact_sha256: source.artifact.sha256.clone(),
    }
}

fn validate_composition_command(
    command: &SfxCompositionCommandV1,
) -> Result<(), SfxPostproductionError> {
    if command.schema_version != SFX_POSTPRODUCTION_SCHEMA_VERSION
        || command.revision == 0
        || usize::try_from(command.revision)
            .ok()
            .is_none_or(|value| value > MAX_COMPOSITION_REVISIONS)
        || command.layers.is_empty()
        || command.layers.len() > 16
        || (command.revision == 1) != command.supersedes_composition_sha256.is_none()
    {
        return Err(postproduction_error(
            SfxPostproductionErrorCode::ContractInvalid,
            "composition",
            "composition version, revision, parent, or layer budget is invalid",
        ));
    }
    validate_id("operationId", &command.operation_id)?;
    validate_id("compositionId", &command.composition_id)?;
    if let Some(parent) = &command.supersedes_composition_sha256 {
        validate_sha256("supersedesCompositionSha256", parent)?;
    }
    let mut layer_ids = HashSet::new();
    let mut roles = HashSet::new();
    for layer in &command.layers {
        validate_id("layers.layerId", &layer.layer_id)?;
        validate_id("layers.requestId", &layer.request_id)?;
        validate_sha256(
            "layers.candidateFingerprintSha256",
            &layer.candidate_fingerprint_sha256,
        )?;
        if !layer_ids.insert(layer.layer_id.clone())
            || !roles.insert(layer.role)
            || !(-60_000..=12_000).contains(&layer.gain_db_milli)
            || layer.offset_frames > 5_760_000
            || layer.trim_start_frames > 5_760_000
            || layer.trim_end_frames > 5_760_000
            || layer
                .trim_start_frames
                .checked_add(layer.trim_end_frames)
                .is_none()
        {
            return Err(postproduction_error(
                SfxPostproductionErrorCode::ContractInvalid,
                "layers",
                "layer ids/roles must be unique and frame/gain controls must be bounded",
            ));
        }
    }
    Ok(())
}

fn validate_rendered_artifact(
    artifact: &SfxRenderedArtifactV1,
) -> Result<(), SfxPostproductionError> {
    validate_relative_path("renderedArtifact.relativePath", &artifact.relative_path)?;
    validate_sha256("renderedArtifact.sha256", &artifact.sha256)?;
    if artifact.bytes < 45
        || artifact.frames == 0
        || artifact.frames > 5_760_000
        || artifact.sample_rate_hz != 48_000
        || ![1, 2].contains(&artifact.channels)
        || artifact.sample_width_bits != 24
    {
        return Err(postproduction_error(
            SfxPostproductionErrorCode::ContractInvalid,
            "renderedArtifact",
            "composition output must be bounded PCM24/48 kHz mono or stereo audio",
        ));
    }
    Ok(())
}

fn validate_composition_revision(
    record: &SfxCompositionRevisionV1,
) -> Result<(), SfxPostproductionError> {
    if record.schema_version != SFX_POSTPRODUCTION_SCHEMA_VERSION
        || record.qualification_granted
        || record.layers.is_empty()
        || record.layers.len() > 16
        || record.revision == 0
        || (record.revision == 1) != record.supersedes_composition_sha256.is_none()
    {
        return Err(postproduction_error(
            SfxPostproductionErrorCode::ContractInvalid,
            "composition",
            "durable composition invariants are invalid",
        ));
    }
    validate_id("composition.operationId", &record.operation_id)?;
    validate_id("composition.compositionId", &record.composition_id)?;
    validate_sha256("composition.commandSha256", &record.command_sha256)?;
    validate_sha256("composition.lineageSha256", &record.lineage_sha256)?;
    if let Some(parent) = &record.supersedes_composition_sha256 {
        validate_sha256("composition.supersedesSha256", parent)?;
    }
    validate_timestamp(&record.created_at)?;
    validate_rendered_artifact(&record.rendered_artifact)?;
    let mut ids = HashSet::new();
    let mut roles = HashSet::new();
    for layer in &record.layers {
        validate_id("composition.layers.layerId", &layer.layer_id)?;
        validate_source_binding(&layer.source)?;
        validate_relative_path(
            "composition.layers.sourceArtifact.relativePath",
            &layer.source_artifact.relative_path,
        )?;
        validate_sha256(
            "composition.layers.sourceArtifact.sha256",
            &layer.source_artifact.sha256,
        )?;
        if layer.source.purpose != SfxReviewedSourcePurpose::Layer
            || layer.source.artifact_sha256 != layer.source_artifact.sha256
            || !ids.insert(layer.layer_id.clone())
            || !roles.insert(layer.role)
            || !(-60_000..=12_000).contains(&layer.gain_db_milli)
            || layer.offset_frames > 5_760_000
            || layer.trim_start_frames > 5_760_000
            || layer.trim_end_frames > 5_760_000
        {
            return Err(postproduction_error(
                SfxPostproductionErrorCode::Tamper,
                "composition.layers",
                "composition layer identity, lineage, source, gain, or frame bounds are invalid",
            ));
        }
    }
    validate_sha256("composition.compositionSha256", &record.composition_sha256)?;
    if record.composition_sha256 != composition_revision_sha256(record)? {
        return Err(postproduction_error(
            SfxPostproductionErrorCode::Tamper,
            "composition.compositionSha256",
            "composition canonical hash does not match its bytes",
        ));
    }
    Ok(())
}

fn validate_composition_append(
    extension: &SfxPostproductionExtensionV1,
    next: &SfxCompositionRevisionV1,
) -> Result<(), SfxPostproductionError> {
    let revisions = extension.compositions.get(&next.composition_id);
    match revisions.and_then(|items| items.last()) {
        None if next.revision == 1 && next.supersedes_composition_sha256.is_none() => Ok(()),
        Some(previous)
            if next.revision == previous.revision.saturating_add(1)
                && next.supersedes_composition_sha256.as_deref()
                    == Some(previous.composition_sha256.as_str())
                && next.lineage_sha256 == previous.lineage_sha256 =>
        {
            Ok(())
        }
        _ => Err(postproduction_error(
            SfxPostproductionErrorCode::Conflict,
            "composition.revision",
            "composition revision must append exactly to the current immutable parent",
        )),
    }
}

fn root_lineage_for_source(
    extension: &SfxPostproductionExtensionV1,
    source: &SfxReviewedSourceProjectionV1,
) -> Result<String, SfxPostproductionError> {
    for plan in extension.layer_requests.values() {
        let child_intent_sha256 = postproduction_hash(&plan.request.intent, "child intent")?;
        if plan.request.request_id == source.request_id
            && child_intent_sha256 == source.intent_sha256
        {
            return Ok(plan.source.intent_sha256.clone());
        }
    }
    Ok(source.intent_sha256.clone())
}

fn root_lineage_for_binding(
    extension: &SfxPostproductionExtensionV1,
    binding: &SfxPostproductionSourceBindingV1,
) -> Result<String, SfxPostproductionError> {
    for plan in extension.layer_requests.values() {
        let child_intent_sha256 = postproduction_hash(&plan.request.intent, "child intent")?;
        if plan.request.request_id == binding.request_id
            && child_intent_sha256 == binding.intent_sha256
        {
            return Ok(plan.source.intent_sha256.clone());
        }
    }
    Ok(binding.intent_sha256.clone())
}

fn resolve_mastering_source(
    service: &SfxPostproductionService,
    document: &ProjectDocument,
    command: &SfxMasteringVariantCommandV1,
) -> Result<SfxMasteringVariantSourceV1, SfxPostproductionError> {
    match &command.source {
        SfxMasteringVariantSourceCommandV1::Reviewed {
            request_id,
            candidate_fingerprint_sha256,
            artifact_kind,
        } => {
            let source = service
                .review
                .resolve_reviewed_source(
                    request_id,
                    candidate_fingerprint_sha256,
                    *artifact_kind,
                    SfxReviewedSourcePurpose::FinishedEffect,
                )
                .map_err(|error| {
                    postproduction_error(
                        SfxPostproductionErrorCode::SourceIneligible,
                        "source",
                        format!("{}: {error}", error.stable_code()),
                    )
                })?;
            Ok(SfxMasteringVariantSourceV1::Reviewed {
                binding: source_binding(&source),
                artifact: source.artifact,
            })
        }
        SfxMasteringVariantSourceCommandV1::Composition {
            composition_id,
            revision,
            composition_sha256,
        } => {
            let extension = extension_or_new(document)?;
            let record = extension
                .compositions
                .get(composition_id)
                .and_then(|items| items.iter().find(|item| item.revision == *revision))
                .ok_or_else(|| {
                    postproduction_error(
                        SfxPostproductionErrorCode::ContractInvalid,
                        "source",
                        "mastering source composition revision does not exist",
                    )
                })?;
            if record.composition_sha256 != *composition_sha256 {
                return Err(postproduction_error(
                    SfxPostproductionErrorCode::Tamper,
                    "source.compositionSha256",
                    "mastering source composition hash is stale or substituted",
                ));
            }
            Ok(SfxMasteringVariantSourceV1::Composition {
                composition_id: record.composition_id.clone(),
                revision: record.revision,
                composition_sha256: record.composition_sha256.clone(),
                lineage_sha256: record.lineage_sha256.clone(),
                artifact: record.rendered_artifact.clone(),
            })
        }
    }
}

fn validate_mastering_variant_command(
    command: &SfxMasteringVariantCommandV1,
) -> Result<(), SfxPostproductionError> {
    if command.schema_version != SFX_POSTPRODUCTION_SCHEMA_VERSION {
        return Err(postproduction_error(
            SfxPostproductionErrorCode::ContractInvalid,
            "schemaVersion",
            "unsupported mastering variant command schema version",
        ));
    }
    validate_id("operationId", &command.operation_id)?;
    match &command.source {
        SfxMasteringVariantSourceCommandV1::Reviewed {
            request_id,
            candidate_fingerprint_sha256,
            ..
        } => {
            validate_id("source.requestId", request_id)?;
            validate_sha256(
                "source.candidateFingerprintSha256",
                candidate_fingerprint_sha256,
            )?;
        }
        SfxMasteringVariantSourceCommandV1::Composition {
            composition_id,
            revision,
            composition_sha256,
        } => {
            validate_id("source.compositionId", composition_id)?;
            if *revision == 0
                || usize::try_from(*revision)
                    .ok()
                    .is_none_or(|value| value > MAX_COMPOSITION_REVISIONS)
            {
                return Err(postproduction_error(
                    SfxPostproductionErrorCode::ContractInvalid,
                    "source.revision",
                    "composition source revision is outside the bounded domain",
                ));
            }
            validate_sha256("source.compositionSha256", composition_sha256)?;
        }
    }
    Ok(())
}

fn validate_mastering_closure(
    closure: &SfxReviewArtifactClosureV1,
    source_sha256: &str,
    profile: SfxMasteringProfile,
) -> Result<(), SfxPostproductionError> {
    validate_relative_path(
        "artifactClosure.raw.relativePath",
        &closure.raw.relative_path,
    )?;
    validate_relative_path(
        "artifactClosure.mastered.relativePath",
        &closure.mastered.relative_path,
    )?;
    validate_relative_path(
        "artifactClosure.audit.relativePath",
        &closure.audit.relative_path,
    )?;
    for (field, value) in [
        ("artifactClosure.raw.sha256", &closure.raw.sha256),
        ("artifactClosure.mastered.sha256", &closure.mastered.sha256),
        ("artifactClosure.audit.sha256", &closure.audit.sha256),
        (
            "artifactClosure.masteringProfileFingerprintSha256",
            &closure.mastering_profile_fingerprint_sha256,
        ),
    ] {
        validate_sha256(field, value)?;
    }
    if closure.raw.sha256 != source_sha256
        || closure.mastering_policy_version != "timbre-sfx-mastering-v1"
        || closure.mastering_profile != profile
        || closure.mastering_profile_fingerprint_sha256 != profile.fingerprint_sha256()
        || closure.mastered.bytes < 45
        || closure.mastered.frames == 0
        || closure.mastered.frames > 5_760_000
        || closure.mastered.sample_rate_hz != 48_000
        || ![1, 2].contains(&closure.mastered.channels)
        || closure.mastered.sample_width_bits != 24
        || closure.action_count < 3
        || closure.action_count > 64
        || !closure.passed
    {
        return Err(postproduction_error(
            SfxPostproductionErrorCode::Tamper,
            "artifactClosure",
            "mastering output does not match the explicit source/profile/audio contract",
        ));
    }
    Ok(())
}

fn validate_mastering_variant(
    variant: &SfxMasteringVariantV1,
) -> Result<(), SfxPostproductionError> {
    if variant.schema_version != SFX_POSTPRODUCTION_SCHEMA_VERSION
        || !variant.awaiting_human_promotion
        || variant.qualification_granted
        || variant.lineage_sha256 != mastering_source_lineage_sha256(&variant.source)?
        || variant.profile != variant.artifact_closure.mastering_profile
    {
        return Err(postproduction_error(
            SfxPostproductionErrorCode::ContractInvalid,
            "masteringVariant",
            "mastering variant state, lineage, or profile invariant is invalid",
        ));
    }
    validate_id("variant.variantId", &variant.variant_id)?;
    validate_id("variant.operationId", &variant.operation_id)?;
    validate_sha256("variant.commandSha256", &variant.command_sha256)?;
    validate_sha256("variant.lineageSha256", &variant.lineage_sha256)?;
    validate_timestamp(&variant.created_at)?;
    validate_mastering_closure(
        &variant.artifact_closure,
        variant.source.source_sha256(),
        variant.profile,
    )?;
    validate_sha256("variant.variantSha256", &variant.variant_sha256)?;
    if variant.variant_sha256 != mastering_variant_sha256(variant)? {
        return Err(postproduction_error(
            SfxPostproductionErrorCode::Tamper,
            "variant.variantSha256",
            "mastering variant canonical hash does not match its bytes",
        ));
    }
    Ok(())
}

fn validate_promotion_submission_shape(
    submission: &SfxHumanPromotionSubmissionV1,
) -> Result<(), SfxPostproductionError> {
    if submission.schema_version != SFX_POSTPRODUCTION_SCHEMA_VERSION
        || submission.reviewer_kind != "human"
        || submission.revision == 0
        || submission.revision > 1_000
        || submission.comparison_variant_ids.len() < 2
        || submission.comparison_variant_ids.len() > 16
        || (submission.revision == 1) != submission.supersedes_promotion_sha256.is_none()
        || submission.notes.chars().count() > 1_000
        || submission.notes.chars().any(char::is_control)
    {
        return Err(postproduction_error(
            SfxPostproductionErrorCode::ContractInvalid,
            "promotion",
            "promotion must be human-only with a bounded revision, comparison set, and safe notes",
        ));
    }
    validate_id("promotionId", &submission.promotion_id)?;
    validate_id("reviewerId", &submission.reviewer_id)?;
    validate_id("selectedVariantId", &submission.selected_variant_id)?;
    validate_sha256("comparisonSetSha256", &submission.comparison_set_sha256)?;
    if let Some(parent) = &submission.supersedes_promotion_sha256 {
        validate_sha256("supersedesPromotionSha256", parent)?;
    }
    let mut ids = HashSet::new();
    for id in &submission.comparison_variant_ids {
        validate_id("comparisonVariantIds", id)?;
        if !ids.insert(id) {
            return Err(postproduction_error(
                SfxPostproductionErrorCode::ContractInvalid,
                "comparisonVariantIds",
                "comparison variant identities must be unique",
            ));
        }
    }
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ComparisonHashItem<'a> {
    variant_id: &'a str,
    variant_sha256: &'a str,
    mastered_sha256: &'a str,
    lineage_sha256: &'a str,
}

fn validate_comparison_set(
    extension: &SfxPostproductionExtensionV1,
    ids: &[String],
) -> Result<(String, String), SfxPostproductionError> {
    let mut variants = Vec::with_capacity(ids.len());
    let mut lineage = None;
    for id in ids {
        let variant = extension.mastering_variants.get(id).ok_or_else(|| {
            postproduction_error(
                SfxPostproductionErrorCode::ContractInvalid,
                "comparisonVariantIds",
                "comparison set contains an unknown mastering variant",
            )
        })?;
        if lineage
            .as_ref()
            .is_some_and(|value: &String| value != &variant.lineage_sha256)
        {
            return Err(postproduction_error(
                SfxPostproductionErrorCode::ContractInvalid,
                "comparisonVariantIds",
                "comparison variants must share one immutable source lineage",
            ));
        }
        lineage = Some(variant.lineage_sha256.clone());
        variants.push(variant);
    }
    variants.sort_by(|left, right| left.variant_id.cmp(&right.variant_id));
    let hashable = variants
        .iter()
        .map(|variant| ComparisonHashItem {
            variant_id: &variant.variant_id,
            variant_sha256: &variant.variant_sha256,
            mastered_sha256: &variant.artifact_closure.mastered.sha256,
            lineage_sha256: &variant.lineage_sha256,
        })
        .collect::<Vec<_>>();
    Ok((
        lineage.ok_or_else(|| {
            postproduction_error(
                SfxPostproductionErrorCode::ContractInvalid,
                "comparisonVariantIds",
                "comparison set is empty",
            )
        })?,
        postproduction_hash(&hashable, "comparison set")?,
    ))
}

fn validate_promotion_parent(
    existing: Option<&SfxPromotionRecordV1>,
    submission: &SfxHumanPromotionSubmissionV1,
) -> Result<(), SfxPostproductionError> {
    match existing {
        None if submission.revision == 1 && submission.supersedes_promotion_sha256.is_none() => {
            Ok(())
        }
        Some(record)
            if submission.revision
                == u32::try_from(record.revisions.len())
                    .unwrap_or(u32::MAX)
                    .saturating_add(1)
                && submission.supersedes_promotion_sha256.as_deref()
                    == Some(record.current_promotion_sha256.as_str()) =>
        {
            Ok(())
        }
        _ => Err(postproduction_error(
            SfxPostproductionErrorCode::Conflict,
            "promotion.revision",
            "promotion revision must append exactly to the current immutable parent",
        )),
    }
}

fn validate_human_promotion_revision(
    revision: &SfxHumanPromotionRevisionV1,
) -> Result<(), SfxPostproductionError> {
    validate_promotion_submission_shape(&revision.submission)?;
    if revision.disposition != "source_development_selection" || revision.qualification_granted {
        return Err(postproduction_error(
            SfxPostproductionErrorCode::ContractInvalid,
            "promotion",
            "promotion must remain a non-qualified source-development selection",
        ));
    }
    validate_sha256("promotion.submissionSha256", &revision.submission_sha256)?;
    if revision.submission_sha256
        != postproduction_hash(&revision.submission, "promotion submission")?
    {
        return Err(postproduction_error(
            SfxPostproductionErrorCode::Tamper,
            "promotion.submissionSha256",
            "promotion submission hash does not match its bytes",
        ));
    }
    validate_sha256("promotion.lineageSha256", &revision.lineage_sha256)?;
    validate_timestamp(&revision.created_at)?;
    validate_sha256("promotion.promotionSha256", &revision.promotion_sha256)?;
    if revision.promotion_sha256 != human_promotion_revision_sha256(revision)? {
        return Err(postproduction_error(
            SfxPostproductionErrorCode::Tamper,
            "promotion.promotionSha256",
            "promotion canonical hash does not match its bytes",
        ));
    }
    Ok(())
}

fn composition_revision_sha256(
    record: &SfxCompositionRevisionV1,
) -> Result<String, SfxPostproductionError> {
    let mut hashable = record.clone();
    hashable.composition_sha256 = zero_sha256();
    postproduction_hash(&hashable, "composition")
}

fn composition_binding_sha256(
    layers: &[SfxResolvedCompositionLayerV1],
) -> Result<String, SfxPostproductionError> {
    let mut bindings = layers
        .iter()
        .map(|layer| {
            (
                &layer.layer_id,
                &layer.source.human_review_sha256,
                &layer.source.artifact_sha256,
            )
        })
        .collect::<Vec<_>>();
    bindings.sort_by(|left, right| left.0.cmp(right.0));
    postproduction_hash(&bindings, "composition binding")
}

fn mastering_variant_sha256(
    variant: &SfxMasteringVariantV1,
) -> Result<String, SfxPostproductionError> {
    let mut hashable = variant.clone();
    hashable.variant_sha256 = zero_sha256();
    postproduction_hash(&hashable, "mastering variant")
}

fn human_promotion_revision_sha256(
    revision: &SfxHumanPromotionRevisionV1,
) -> Result<String, SfxPostproductionError> {
    let mut hashable = revision.clone();
    hashable.promotion_sha256 = zero_sha256();
    postproduction_hash(&hashable, "human promotion")
}

fn composition_event_object_id(composition_id: &str, revision: u32) -> String {
    format!("{composition_id}.r{revision}")
}

fn promotion_event_object_id(promotion_id: &str, revision: u32) -> String {
    format!("{promotion_id}.r{revision}")
}

fn validate_relative_path(field: &'static str, value: &str) -> Result<(), SfxPostproductionError> {
    if value.is_empty()
        || value.len() > 240
        || value.contains('\\')
        || value.starts_with('/')
        || value
            .split('/')
            .any(|segment| segment.is_empty() || segment == "." || segment == "..")
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-' | b'/'))
    {
        return Err(postproduction_error(
            SfxPostproductionErrorCode::ContractInvalid,
            field,
            "must be a bounded safe managed relative path",
        ));
    }
    Ok(())
}

pub fn validate_known_sfx_postproduction_extension(
    document: &ProjectDocument,
) -> Result<(), SfxPostproductionError> {
    let Some(value) = document.extensions().get(SFX_POSTPRODUCTION_EXTENSION_KEY) else {
        return Ok(());
    };
    let extension: SfxPostproductionExtensionV1 =
        serde_json::from_value(serde_json::to_value(value).map_err(|error| {
            postproduction_error(
                SfxPostproductionErrorCode::ContractInvalid,
                "extension",
                format!("encode domain extension value: {error}"),
            )
        })?)
        .map_err(|error| {
            postproduction_error(
                SfxPostproductionErrorCode::ContractInvalid,
                "extension",
                format!("decode strict SFX post-production extension: {error}"),
            )
        })?;
    validate_extension(&extension)?;
    for plan in extension.layer_requests.values() {
        let source = &plan.source;
        crate::sfx_candidate_review::validate_postproduction_source_binding(
            document,
            &source.request_id,
            &source.request_fingerprint_sha256,
            &source.intent_sha256,
            &source.candidate_fingerprint_sha256,
            &source.technical_assessment_sha256,
            &source.human_review_sha256,
            source.purpose,
            source.artifact_kind,
            &source.artifact_sha256,
        )
        .map_err(|error| {
            postproduction_error(
                SfxPostproductionErrorCode::Tamper,
                "source",
                format!("{}: {error}", error.stable_code()),
            )
        })?;
    }
    for layer in extension
        .compositions
        .values()
        .flatten()
        .flat_map(|record| &record.layers)
    {
        validate_review_source_binding(document, &layer.source)?;
    }
    for variant in extension.mastering_variants.values() {
        if let SfxMasteringVariantSourceV1::Reviewed { binding, .. } = &variant.source {
            validate_review_source_binding(document, binding)?;
        }
    }
    Ok(())
}

fn validate_review_source_binding(
    document: &ProjectDocument,
    source: &SfxPostproductionSourceBindingV1,
) -> Result<(), SfxPostproductionError> {
    crate::sfx_candidate_review::validate_postproduction_source_binding(
        document,
        &source.request_id,
        &source.request_fingerprint_sha256,
        &source.intent_sha256,
        &source.candidate_fingerprint_sha256,
        &source.technical_assessment_sha256,
        &source.human_review_sha256,
        source.purpose,
        source.artifact_kind,
        &source.artifact_sha256,
    )
    .map_err(|error| {
        postproduction_error(
            SfxPostproductionErrorCode::Tamper,
            "source",
            format!("{}: {error}", error.stable_code()),
        )
    })
}

fn extension_or_new(
    document: &ProjectDocument,
) -> Result<SfxPostproductionExtensionV1, SfxPostproductionError> {
    let Some(value) = document.extensions().get(SFX_POSTPRODUCTION_EXTENSION_KEY) else {
        return Ok(SfxPostproductionExtensionV1 {
            schema_version: SFX_POSTPRODUCTION_SCHEMA_VERSION.to_owned(),
            layer_requests: BTreeMap::new(),
            compositions: BTreeMap::new(),
            mastering_variants: BTreeMap::new(),
            promotions: BTreeMap::new(),
            events: Vec::new(),
            event_count: 0,
            event_head_sha256: None,
            qualification_granted: false,
        });
    };
    let extension: SfxPostproductionExtensionV1 =
        serde_json::from_value(serde_json::to_value(value).map_err(|error| {
            postproduction_error(
                SfxPostproductionErrorCode::ContractInvalid,
                "extension",
                format!("encode extension value: {error}"),
            )
        })?)
        .map_err(|error| {
            postproduction_error(
                SfxPostproductionErrorCode::ContractInvalid,
                "extension",
                format!("decode strict extension: {error}"),
            )
        })?;
    validate_extension(&extension)?;
    Ok(extension)
}

fn set_extension(
    document: &mut ProjectDocument,
    extension: &SfxPostproductionExtensionV1,
    timestamp: &str,
) -> Result<(), SfxPostproductionError> {
    validate_extension(extension)?;
    let value: ExtensionValue =
        serde_json::from_value(serde_json::to_value(extension).map_err(|error| {
            postproduction_error(
                SfxPostproductionErrorCode::ContractInvalid,
                "extension",
                format!("encode extension: {error}"),
            )
        })?)
        .map_err(|error| {
            postproduction_error(
                SfxPostproductionErrorCode::ContractInvalid,
                "extension",
                format!("map extension into ProjectDocument: {error}"),
            )
        })?;
    document
        .set_extension(SFX_POSTPRODUCTION_EXTENSION_KEY, value, timestamp)
        .map_err(|error| {
            postproduction_error(
                SfxPostproductionErrorCode::Storage,
                "extension",
                error.to_string(),
            )
        })?;
    Ok(())
}

fn validate_extension(
    extension: &SfxPostproductionExtensionV1,
) -> Result<(), SfxPostproductionError> {
    if extension.schema_version != SFX_POSTPRODUCTION_SCHEMA_VERSION
        || extension.qualification_granted
        || extension.layer_requests.len() > MAX_LAYER_REQUESTS
        || extension.compositions.len() > MAX_COMPOSITIONS
        || extension
            .compositions
            .values()
            .any(|revisions| revisions.is_empty() || revisions.len() > MAX_COMPOSITION_REVISIONS)
        || extension.mastering_variants.len() > MAX_MASTERING_VARIANTS
        || extension.promotions.len() > MAX_PROMOTIONS
        || extension.events.len() > MAX_POSTPRODUCTION_EVENTS
    {
        return Err(postproduction_error(
            SfxPostproductionErrorCode::ContractInvalid,
            "extension",
            "post-production extension version, budget, or qualification invariant is invalid",
        ));
    }
    for (operation_id, plan) in &extension.layer_requests {
        if operation_id != &plan.operation_id {
            return Err(postproduction_error(
                SfxPostproductionErrorCode::Tamper,
                "layerRequests",
                "layer request map key does not match the immutable operation id",
            ));
        }
        validate_layer_request_plan(plan)?;
    }
    let mut composition_operations = HashSet::new();
    for (composition_id, revisions) in &extension.compositions {
        let mut previous = None;
        for (index, revision) in revisions.iter().enumerate() {
            validate_composition_revision(revision)?;
            if revision.layers.iter().any(|layer| {
                root_lineage_for_binding(extension, &layer.source)
                    .map_or(true, |lineage| lineage != revision.lineage_sha256)
            }) {
                return Err(postproduction_error(
                    SfxPostproductionErrorCode::Tamper,
                    "compositions.lineageSha256",
                    "composition layer does not resolve to the recorded root intent lineage",
                ));
            }
            let expected_revision = u32::try_from(index).unwrap_or(u32::MAX).saturating_add(1);
            if revision.composition_id != *composition_id
                || revision.revision != expected_revision
                || revision.supersedes_composition_sha256 != previous
                || !composition_operations.insert(revision.operation_id.clone())
            {
                return Err(postproduction_error(
                    SfxPostproductionErrorCode::Tamper,
                    "compositions",
                    "composition map identity, revision chain, or operation uniqueness is invalid",
                ));
            }
            previous = Some(revision.composition_sha256.clone());
        }
    }
    let mut mastering_operations = HashSet::new();
    let mut source_profiles = HashSet::new();
    for (variant_id, variant) in &extension.mastering_variants {
        validate_mastering_variant(variant)?;
        let source_profile_key = format!(
            "{}:{}:{}:{}",
            variant.lineage_sha256,
            variant.profile.as_str(),
            variant.artifact_closure.mastering_policy_version,
            variant
                .artifact_closure
                .mastering_profile_fingerprint_sha256
        );
        if variant_id != &variant.variant_id
            || !mastering_operations.insert(variant.operation_id.clone())
            || !source_profiles.insert(source_profile_key)
        {
            return Err(postproduction_error(
                SfxPostproductionErrorCode::Tamper,
                "masteringVariants",
                "mastering variant identity, operation, or source/profile uniqueness is invalid",
            ));
        }
        if let SfxMasteringVariantSourceV1::Composition {
            composition_id,
            revision,
            composition_sha256,
            lineage_sha256,
            artifact,
        } = &variant.source
        {
            let source = extension
                .compositions
                .get(composition_id)
                .and_then(|items| items.iter().find(|item| item.revision == *revision))
                .ok_or_else(|| {
                    postproduction_error(
                        SfxPostproductionErrorCode::Tamper,
                        "masteringVariants.source",
                        "mastering variant composition source is unresolved",
                    )
                })?;
            if source.composition_sha256 != *composition_sha256
                || source.lineage_sha256 != *lineage_sha256
                || source.rendered_artifact != *artifact
            {
                return Err(postproduction_error(
                    SfxPostproductionErrorCode::Tamper,
                    "masteringVariants.source",
                    "mastering variant composition source binding is stale",
                ));
            }
        }
    }
    for (promotion_id, record) in &extension.promotions {
        if record.revisions.is_empty()
            || record.revisions.len() > 1_000
            || record.current_promotion_sha256
                != record
                    .revisions
                    .last()
                    .map(|revision| revision.promotion_sha256.clone())
                    .unwrap_or_default()
        {
            return Err(postproduction_error(
                SfxPostproductionErrorCode::Tamper,
                "promotions",
                "promotion current pointer or bounded revision set is invalid",
            ));
        }
        let mut previous = None;
        let mut frozen_lineage = None;
        for (index, revision) in record.revisions.iter().enumerate() {
            validate_human_promotion_revision(revision)?;
            let expected_revision = u32::try_from(index).unwrap_or(u32::MAX).saturating_add(1);
            if revision.submission.promotion_id != *promotion_id
                || revision.submission.revision != expected_revision
                || revision.submission.supersedes_promotion_sha256 != previous
                || frozen_lineage
                    .as_ref()
                    .is_some_and(|value: &String| value != &revision.lineage_sha256)
            {
                return Err(postproduction_error(
                    SfxPostproductionErrorCode::Tamper,
                    "promotions",
                    "promotion identity, parent chain, or lineage is invalid",
                ));
            }
            let (lineage, set_hash) =
                validate_comparison_set(extension, &revision.submission.comparison_variant_ids)?;
            if lineage != revision.lineage_sha256
                || set_hash != revision.submission.comparison_set_sha256
                || !revision
                    .submission
                    .comparison_variant_ids
                    .contains(&revision.submission.selected_variant_id)
            {
                return Err(postproduction_error(
                    SfxPostproductionErrorCode::Tamper,
                    "promotions",
                    "promotion comparison set or selected variant is stale",
                ));
            }
            frozen_lineage = Some(lineage);
            previous = Some(revision.promotion_sha256.clone());
        }
    }
    if usize::try_from(extension.event_count).ok() != Some(extension.events.len())
        || extension.event_head_sha256.as_deref()
            != extension
                .events
                .last()
                .map(|event| event.event_sha256.as_str())
    {
        return Err(postproduction_error(
            SfxPostproductionErrorCode::Tamper,
            "events",
            "event count or committed head does not match the append-only log",
        ));
    }
    let mut previous = None;
    let mut event_ids = HashSet::new();
    let mut referenced_operations = HashSet::new();
    for (index, event) in extension.events.iter().enumerate() {
        let expected_sequence = u32::try_from(index).unwrap_or(u32::MAX).saturating_add(1);
        validate_id("event.eventId", &event.event_id)?;
        validate_id("event.objectId", &event.object_id)?;
        validate_sha256("event.objectSha256", &event.object_sha256)?;
        validate_sha256("event.bindingSha256", &event.binding_sha256)?;
        validate_timestamp(&event.created_at)?;
        if event.sequence != expected_sequence
            || event.previous_event_sha256 != previous
            || event.event_id != postproduction_event_id(event)?
            || event.event_sha256 != postproduction_event_sha256(event)?
            || !event_ids.insert(event.event_id.clone())
        {
            return Err(postproduction_error(
                SfxPostproductionErrorCode::Tamper,
                "events",
                "event sequence, chain, identity, or canonical hash is invalid",
            ));
        }
        let event_valid = match event.kind {
            SfxPostproductionEventKind::LayerRequestDerived => extension
                .layer_requests
                .get(&event.object_id)
                .is_some_and(|plan| {
                    event.object_sha256 == plan.plan_sha256
                        && event.binding_sha256 == plan.source.human_review_sha256
                }),
            SfxPostproductionEventKind::CompositionRendered => extension
                .compositions
                .values()
                .flatten()
                .find(|record| {
                    composition_event_object_id(&record.composition_id, record.revision)
                        == event.object_id
                })
                .is_some_and(|record| {
                    event.object_sha256 == record.composition_sha256
                        && composition_binding_sha256(&record.layers)
                            .is_ok_and(|hash| hash == event.binding_sha256)
                }),
            SfxPostproductionEventKind::MasteringVariantCreated => extension
                .mastering_variants
                .get(&event.object_id)
                .is_some_and(|variant| {
                    event.object_sha256 == variant.variant_sha256
                        && event.binding_sha256 == variant.source.source_sha256()
                }),
            SfxPostproductionEventKind::HumanPromotionAppended => extension
                .promotions
                .values()
                .flat_map(|record| &record.revisions)
                .find(|revision| {
                    promotion_event_object_id(
                        &revision.submission.promotion_id,
                        revision.submission.revision,
                    ) == event.object_id
                })
                .is_some_and(|revision| {
                    event.object_sha256 == revision.promotion_sha256
                        && event.binding_sha256 == revision.submission.comparison_set_sha256
                }),
        };
        if !event_valid || !referenced_operations.insert(event.object_id.clone()) {
            return Err(postproduction_error(
                SfxPostproductionErrorCode::Tamper,
                "events",
                "event kind, object hash, source review, or uniqueness is invalid",
            ));
        }
        previous = Some(event.event_sha256.clone());
    }
    let expected_objects = extension.layer_requests.len()
        + extension.compositions.values().map(Vec::len).sum::<usize>()
        + extension.mastering_variants.len()
        + extension
            .promotions
            .values()
            .map(|record| record.revisions.len())
            .sum::<usize>();
    if referenced_operations.len() != expected_objects {
        return Err(postproduction_error(
            SfxPostproductionErrorCode::Tamper,
            "events",
            "one or more durable layer requests have no append-only creation event",
        ));
    }
    Ok(())
}

fn append_event(
    extension: &mut SfxPostproductionExtensionV1,
    kind: SfxPostproductionEventKind,
    object_id: &str,
    object_sha256: &str,
    binding_sha256: &str,
    created_at: &str,
) -> Result<(), SfxPostproductionError> {
    if extension.events.len() >= MAX_POSTPRODUCTION_EVENTS {
        return Err(postproduction_error(
            SfxPostproductionErrorCode::ContractInvalid,
            "events",
            "post-production event budget is exhausted",
        ));
    }
    let mut event = SfxPostproductionEventV1 {
        event_id: String::new(),
        sequence: u32::try_from(extension.events.len())
            .unwrap_or(u32::MAX)
            .saturating_add(1),
        kind,
        object_id: object_id.to_owned(),
        object_sha256: object_sha256.to_owned(),
        binding_sha256: binding_sha256.to_owned(),
        created_at: created_at.to_owned(),
        previous_event_sha256: extension.event_head_sha256.clone(),
        event_sha256: zero_sha256(),
    };
    event.event_id = postproduction_event_id(&event)?;
    event.event_sha256 = postproduction_event_sha256(&event)?;
    extension.event_head_sha256 = Some(event.event_sha256.clone());
    extension.events.push(event);
    extension.event_count = u32::try_from(extension.events.len()).map_err(|_| {
        postproduction_error(
            SfxPostproductionErrorCode::ContractInvalid,
            "events",
            "post-production event count overflowed",
        )
    })?;
    Ok(())
}

fn layer_request_plan_sha256(
    plan: &SfxLayerRequestPlanV1,
) -> Result<String, SfxPostproductionError> {
    let mut hashable = plan.clone();
    hashable.plan_sha256 = zero_sha256();
    postproduction_hash(&hashable, "plan")
}

fn mastering_source_lineage_sha256(
    source: &SfxMasteringVariantSourceV1,
) -> Result<String, SfxPostproductionError> {
    postproduction_hash(source, "mastering source lineage")
}

fn mastering_variant_matches_identity(
    variant: &SfxMasteringVariantV1,
    source_lineage_sha256: &str,
    profile: SfxMasteringProfile,
) -> bool {
    variant.lineage_sha256 == source_lineage_sha256
        && variant.profile == profile
        && variant.artifact_closure.mastering_policy_version == "timbre-sfx-mastering-v1"
        && variant
            .artifact_closure
            .mastering_profile_fingerprint_sha256
            == profile.fingerprint_sha256()
}

fn postproduction_event_id(
    event: &SfxPostproductionEventV1,
) -> Result<String, SfxPostproductionError> {
    let mut hashable = event.clone();
    hashable.event_id.clear();
    hashable.event_sha256 = zero_sha256();
    let hash = postproduction_hash(&hashable, "event id")?;
    Ok(format!("sfx-post-event-{}", &hash[..24]))
}

fn postproduction_event_sha256(
    event: &SfxPostproductionEventV1,
) -> Result<String, SfxPostproductionError> {
    let mut hashable = event.clone();
    hashable.event_sha256 = zero_sha256();
    postproduction_hash(&hashable, "event")
}

fn postproduction_hash<T: Serialize>(
    value: &T,
    field: &'static str,
) -> Result<String, SfxPostproductionError> {
    canonical_sha256(value).map_err(|error| {
        postproduction_error(
            SfxPostproductionErrorCode::ContractInvalid,
            field,
            error.to_string(),
        )
    })
}

fn validate_id(field: &'static str, value: &str) -> Result<(), SfxPostproductionError> {
    if value.is_empty()
        || value.len() > 128
        || !value.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"._-".contains(&byte)
        })
        || !value
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
    {
        return Err(postproduction_error(
            SfxPostproductionErrorCode::ContractInvalid,
            field,
            "must be a bounded lowercase ASCII identifier",
        ));
    }
    Ok(())
}

fn validate_sha256(field: &'static str, value: &str) -> Result<(), SfxPostproductionError> {
    if value.len() != 64
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(postproduction_error(
            SfxPostproductionErrorCode::ContractInvalid,
            field,
            "must be a lowercase SHA-256",
        ));
    }
    Ok(())
}

fn validate_timestamp(value: &str) -> Result<(), SfxPostproductionError> {
    let bytes = value.as_bytes();
    if bytes.len() != 20
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes[10] != b'T'
        || bytes[13] != b':'
        || bytes[16] != b':'
        || bytes[19] != b'Z'
        || bytes
            .iter()
            .enumerate()
            .any(|(index, byte)| ![4, 7, 10, 13, 16, 19].contains(&index) && !byte.is_ascii_digit())
    {
        return Err(postproduction_error(
            SfxPostproductionErrorCode::ContractInvalid,
            "createdAt",
            "must be a canonical UTC RFC3339 second timestamp",
        ));
    }
    Ok(())
}

fn zero_sha256() -> String {
    "0".repeat(64)
}

fn storage_error(error: impl Display) -> SfxPostproductionError {
    postproduction_error(
        SfxPostproductionErrorCode::Storage,
        "storage",
        error.to_string(),
    )
}

fn postproduction_error(
    code: SfxPostproductionErrorCode,
    field: &'static str,
    message: impl Into<String>,
) -> SfxPostproductionError {
    SfxPostproductionError {
        code,
        field,
        message: message.into(),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    };

    use timbre_domain::{ProjectDocument, ProjectRevision};

    use super::*;

    fn sha(character: char) -> String {
        character.to_string().repeat(64)
    }

    #[derive(Debug)]
    struct FixtureResolver {
        source: SfxReviewedSourceProjectionV1,
    }

    impl SfxReviewedSourceResolverPort for FixtureResolver {
        fn resolve_reviewed_source(
            &self,
            request_id: &str,
            candidate_fingerprint_sha256: &str,
            artifact_kind: SfxReviewedArtifactKind,
            purpose: SfxReviewedSourcePurpose,
        ) -> Result<SfxReviewedSourceProjectionV1, crate::SfxCandidateReviewError> {
            if request_id != self.source.request_id
                || candidate_fingerprint_sha256 != self.source.candidate_fingerprint_sha256
                || artifact_kind != self.source.artifact_kind
            {
                return Err(crate::SfxCandidateReviewError {
                    code: crate::SfxCandidateReviewErrorCode::BatchNotFound,
                    field: "source",
                    message: "fixture source mismatch".to_owned(),
                });
            }
            let mut source = self.source.clone();
            source.purpose = purpose;
            Ok(source)
        }
    }

    #[derive(Debug)]
    struct MemoryStore {
        document: Mutex<ProjectDocument>,
    }

    impl ProjectDocumentStorePort for MemoryStore {
        fn load(&self) -> Result<ValidatedProjectDocument, crate::ProjectDocumentStoreError> {
            ValidatedProjectDocument::new(self.document.lock().expect("document").clone())
        }

        fn compare_and_swap(
            &self,
            expected_revision: ProjectRevision,
            document: &ValidatedProjectDocument,
        ) -> Result<ProjectDocumentStoreCasOutcome, crate::ProjectDocumentStoreError> {
            let mut current = self.document.lock().expect("document");
            if current.revision() != expected_revision {
                return Ok(ProjectDocumentStoreCasOutcome::Conflict {
                    current: ValidatedProjectDocument::new(current.clone())?,
                });
            }
            *current = document.document().clone();
            Ok(ProjectDocumentStoreCasOutcome::Applied {
                document: ValidatedProjectDocument::new(current.clone())?,
            })
        }
    }

    #[derive(Debug)]
    struct FixedClock;

    impl SfxReviewClock for FixedClock {
        fn now_rfc3339(&self) -> String {
            "2026-08-15T12:00:00Z".to_owned()
        }
    }

    #[derive(Debug, Default)]
    struct FakeProcessors {
        renders: AtomicUsize,
        masters: AtomicUsize,
    }

    impl SfxCompositionRendererPort for FakeProcessors {
        fn render_composition(
            &self,
            input: &SfxCompositionRenderInputV1,
        ) -> Result<SfxRenderedArtifactV1, SfxPostproductionProcessorFailure> {
            self.renders.fetch_add(1, Ordering::SeqCst);
            Ok(SfxRenderedArtifactV1 {
                relative_path: format!(
                    "postproduction/{}.r{}.wav",
                    input.composition_id, input.revision
                ),
                sha256: sha('f'),
                bytes: 144_044,
                frames: 48_000,
                sample_rate_hz: 48_000,
                channels: 1,
                sample_width_bits: 24,
            })
        }
    }

    impl SfxMasteringProcessorPort for FakeProcessors {
        fn master_variant(
            &self,
            input: &SfxMasteringVariantInputV1,
        ) -> Result<SfxReviewArtifactClosureV1, SfxPostproductionProcessorFailure> {
            self.masters.fetch_add(1, Ordering::SeqCst);
            let source_sha256 = input.source.source_sha256().to_owned();
            let profile_character = match input.profile {
                SfxMasteringProfile::GeneralTransparent => 'b',
                SfxMasteringProfile::ImpactHeavy => 'c',
                _ => 'd',
            };
            Ok(SfxReviewArtifactClosureV1 {
                raw: SfxManagedArtifactRefV1 {
                    relative_path: format!("postproduction/{}.raw.wav", input.operation_id),
                    sha256: source_sha256,
                },
                mastered: crate::SfxMasteredArtifactRefV1 {
                    relative_path: format!("postproduction/{}.wav", input.operation_id),
                    sha256: sha(profile_character),
                    bytes: 144_044,
                    frames: 48_000,
                    sample_rate_hz: 48_000,
                    channels: 1,
                    sample_width_bits: 24,
                },
                audit: SfxManagedArtifactRefV1 {
                    relative_path: format!("postproduction/{}.mastering.json", input.operation_id),
                    sha256: sha('d'),
                },
                mastering_policy_version: "timbre-sfx-mastering-v1".to_owned(),
                mastering_profile: input.profile,
                mastering_profile_fingerprint_sha256: input.profile.fingerprint_sha256().to_owned(),
                raw_metrics: fixed_metrics_fixture(),
                final_metrics: fixed_metrics_fixture(),
                action_count: 3,
                passed: true,
            })
        }
    }

    #[derive(Debug)]
    struct FakeArtifactReader;

    impl SfxReviewArtifactReaderPort for FakeArtifactReader {
        fn read_verified(
            &self,
            artifact: &SfxManagedArtifactRefV1,
            maximum_bytes: u64,
        ) -> Result<Vec<u8>, crate::SfxReviewArtifactReadFailure> {
            assert!(artifact.relative_path.starts_with("postproduction/"));
            assert_eq!(maximum_bytes, 64 * 1024 * 1024);
            Ok(vec![0; 144_044])
        }
    }

    fn fixed_metrics_fixture() -> crate::SfxMasteringMetricsFixedV1 {
        crate::SfxMasteringMetricsFixedV1 {
            peak_dbfs_milli: -6_000,
            rms_dbfs_milli: -18_000,
            sub_bass_ratio_ppm: 100_000,
            body_ratio_ppm: 200_000,
            presence_ratio_ppm: 300_000,
            harsh_band_ratio_ppm: 50_000,
            harsh_center_hz_milli: 2_000_000,
            dominant_frequency_hz_milli: 440_000,
        }
    }

    #[test]
    fn layer_command_is_strict_and_keeps_the_frozen_candidate_budget() {
        let command = SfxLayerRequestCommandV1 {
            schema_version: SFX_POSTPRODUCTION_SCHEMA_VERSION.to_owned(),
            operation_id: "layer-operation-01".to_owned(),
            parent_request_id: "request-01".to_owned(),
            candidate_fingerprint_sha256: sha('a'),
            source_artifact_kind: SfxReviewedArtifactKind::Raw,
            layer_role: SfxLayerRole::Transient,
            candidate_count: 2,
        };
        validate_layer_request_command(&command).expect("valid command");
        let mut below = command.clone();
        below.candidate_count = 1;
        assert!(validate_layer_request_command(&below).is_err());
        let mut above = command.clone();
        above.candidate_count = 9;
        assert!(validate_layer_request_command(&above).is_err());
        let mut future = serde_json::to_value(command).expect("command JSON");
        future["provider"] = serde_json::json!("stable_audio_3");
        assert!(serde_json::from_value::<SfxLayerRequestCommandV1>(future).is_err());
    }

    #[test]
    fn managed_relative_paths_match_the_ascii_schema_grammar() {
        validate_relative_path(
            "artifact.relativePath",
            "postproduction/composition-01.r1.wav",
        )
        .expect("safe managed path");
        for unsafe_path in [
            "foo//bar.wav",
            "foo/./bar.wav",
            "foo/../bar.wav",
            "foo/",
            "C:/bar.wav",
            "音效.wav",
        ] {
            assert!(
                validate_relative_path("artifact.relativePath", unsafe_path).is_err(),
                "{unsafe_path}"
            );
        }
    }

    #[test]
    fn extension_rejects_deleted_reordered_or_rehashed_events() {
        let mut extension = SfxPostproductionExtensionV1 {
            schema_version: SFX_POSTPRODUCTION_SCHEMA_VERSION.to_owned(),
            layer_requests: BTreeMap::new(),
            compositions: BTreeMap::new(),
            mastering_variants: BTreeMap::new(),
            promotions: BTreeMap::new(),
            events: Vec::new(),
            event_count: 0,
            event_head_sha256: None,
            qualification_granted: false,
        };
        assert!(validate_extension(&extension).is_ok());
        append_event(
            &mut extension,
            SfxPostproductionEventKind::LayerRequestDerived,
            "missing-operation",
            &sha('a'),
            &sha('b'),
            "2026-08-15T00:00:00Z",
        )
        .expect("event bytes");
        assert_eq!(
            validate_extension(&extension)
                .expect_err("orphan event")
                .code,
            SfxPostproductionErrorCode::Tamper
        );
    }

    #[test]
    fn composition_mastering_and_promotion_commands_are_strict_and_explicit() {
        let composition: SfxCompositionCommandV1 = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/sfx/sfx-composition-command.v1.json"
        )))
        .expect("composition fixture");
        validate_composition_command(&composition).expect("composition command");
        let mut duplicate = composition.clone();
        let mut second = duplicate.layers[0].clone();
        second.layer_id = "transient-02".to_owned();
        duplicate.layers.push(second);
        assert!(validate_composition_command(&duplicate).is_err());

        let mastering: SfxMasteringVariantCommandV1 = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/sfx/sfx-mastering-variant-command.v1.json"
        )))
        .expect("mastering fixture");
        validate_mastering_variant_command(&mastering).expect("mastering command");
        for profile in SfxMasteringProfile::ALL {
            let mut explicit = mastering.clone();
            explicit.profile = profile;
            validate_mastering_variant_command(&explicit).expect("all typed profiles");
            let encoded = serde_json::to_value(explicit).expect("profile JSON");
            assert_eq!(encoded["profile"], profile.as_str());
        }
        let mut automatic = serde_json::to_value(mastering).expect("mastering JSON");
        automatic["profile"] = serde_json::json!("auto");
        assert!(serde_json::from_value::<SfxMasteringVariantCommandV1>(automatic).is_err());

        let promotion: SfxHumanPromotionSubmissionV1 = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/sfx/sfx-postproduction-promotion.v1.json"
        )))
        .expect("promotion fixture");
        validate_promotion_submission_shape(&promotion).expect("human promotion");
        let mut machine = promotion.clone();
        machine.reviewer_kind = "ai".to_owned();
        assert!(validate_promotion_submission_shape(&machine).is_err());
        let mut one = promotion;
        one.comparison_variant_ids.truncate(1);
        assert!(validate_promotion_submission_shape(&one).is_err());
    }

    #[test]
    fn full_postproduction_chain_is_append_only_idempotent_and_human_only() {
        let (document, source) =
            crate::sfx_candidate_review::tests::postproduction_reviewed_source_fixture();
        let store = Arc::new(MemoryStore {
            document: Mutex::new(document),
        });
        let processors = Arc::new(FakeProcessors::default());
        let service = SfxPostproductionService::new(
            Arc::new(FixtureResolver {
                source: source.clone(),
            }),
            store.clone(),
            Arc::new(FixedClock),
        )
        .with_composition_renderer(processors.clone())
        .with_mastering_processor(processors.clone())
        .with_artifact_reader(Arc::new(FakeArtifactReader));

        let layer_plan = service
            .derive_layer_request(SfxLayerRequestCommandV1 {
                schema_version: SFX_POSTPRODUCTION_SCHEMA_VERSION.to_owned(),
                operation_id: "layer-operation-full-01".to_owned(),
                parent_request_id: source.request_id.clone(),
                candidate_fingerprint_sha256: source.candidate_fingerprint_sha256.clone(),
                source_artifact_kind: source.artifact_kind,
                layer_role: SfxLayerRole::Transient,
                candidate_count: 2,
            })
            .expect("layer request");
        assert!(!layer_plan.qualification_granted);

        let composition_command = SfxCompositionCommandV1 {
            schema_version: SFX_POSTPRODUCTION_SCHEMA_VERSION.to_owned(),
            operation_id: "composition-operation-full-01".to_owned(),
            composition_id: "composition-full-01".to_owned(),
            revision: 1,
            supersedes_composition_sha256: None,
            layers: vec![SfxCompositionLayerCommandV1 {
                layer_id: "transient-01".to_owned(),
                request_id: source.request_id.clone(),
                candidate_fingerprint_sha256: source.candidate_fingerprint_sha256.clone(),
                artifact_kind: source.artifact_kind,
                role: SfxLayerRole::Transient,
                gain_db_milli: 0,
                offset_frames: 0,
                trim_start_frames: 0,
                trim_end_frames: 0,
            }],
        };
        let composition = service
            .create_composition(composition_command.clone())
            .expect("composition");
        let replay = service
            .create_composition(composition_command)
            .expect("composition replay");
        assert_eq!(replay, composition);
        assert_eq!(processors.renders.load(Ordering::SeqCst), 1);

        let make_variant = |operation_id: &str, profile| {
            service
                .create_mastering_variant(SfxMasteringVariantCommandV1 {
                    schema_version: SFX_POSTPRODUCTION_SCHEMA_VERSION.to_owned(),
                    operation_id: operation_id.to_owned(),
                    source: SfxMasteringVariantSourceCommandV1::Composition {
                        composition_id: composition.composition_id.clone(),
                        revision: composition.revision,
                        composition_sha256: composition.composition_sha256.clone(),
                    },
                    profile,
                })
                .expect("mastering variant")
        };
        let concurrent_command = SfxMasteringVariantCommandV1 {
            schema_version: SFX_POSTPRODUCTION_SCHEMA_VERSION.to_owned(),
            operation_id: "mastering-operation-full-01".to_owned(),
            source: SfxMasteringVariantSourceCommandV1::Composition {
                composition_id: composition.composition_id.clone(),
                revision: composition.revision,
                composition_sha256: composition.composition_sha256.clone(),
            },
            profile: SfxMasteringProfile::GeneralTransparent,
        };
        let handles: Vec<_> = (0..50)
            .map(|_| {
                let concurrent_service = service.clone();
                let concurrent_command = concurrent_command.clone();
                std::thread::spawn(move || {
                    concurrent_service
                        .create_mastering_variant(concurrent_command)
                        .expect("concurrent mastering replay")
                })
            })
            .collect();
        let concurrent_results: Vec<_> = handles
            .into_iter()
            .map(|handle| handle.join().expect("concurrent mastering thread"))
            .collect();
        let general = concurrent_results[0].clone();
        assert!(concurrent_results.iter().all(|item| item == &general));
        let impact = make_variant(
            "mastering-operation-full-02",
            SfxMasteringProfile::ImpactHeavy,
        );
        assert_ne!(general.variant_sha256, impact.variant_sha256);
        assert!(general.awaiting_human_promotion && impact.awaiting_human_promotion);
        let second_composition = service
            .create_composition(SfxCompositionCommandV1 {
                schema_version: SFX_POSTPRODUCTION_SCHEMA_VERSION.to_owned(),
                operation_id: "composition-operation-full-02".to_owned(),
                composition_id: "composition-full-02".to_owned(),
                revision: 1,
                supersedes_composition_sha256: None,
                layers: vec![SfxCompositionLayerCommandV1 {
                    layer_id: "transient-02".to_owned(),
                    request_id: source.request_id.clone(),
                    candidate_fingerprint_sha256: source.candidate_fingerprint_sha256.clone(),
                    artifact_kind: source.artifact_kind,
                    role: SfxLayerRole::Transient,
                    gain_db_milli: 0,
                    offset_frames: 0,
                    trim_start_frames: 0,
                    trim_end_frames: 0,
                }],
            })
            .expect("same-bytes distinct composition source");
        assert_eq!(
            second_composition.rendered_artifact.sha256,
            composition.rendered_artifact.sha256
        );
        let different_source_same_bytes = service
            .create_mastering_variant(SfxMasteringVariantCommandV1 {
                schema_version: SFX_POSTPRODUCTION_SCHEMA_VERSION.to_owned(),
                operation_id: "mastering-operation-full-03".to_owned(),
                source: SfxMasteringVariantSourceCommandV1::Composition {
                    composition_id: second_composition.composition_id.clone(),
                    revision: second_composition.revision,
                    composition_sha256: second_composition.composition_sha256.clone(),
                },
                profile: SfxMasteringProfile::GeneralTransparent,
            })
            .expect("same bytes but distinct exact source identity");
        assert_ne!(different_source_same_bytes.variant_id, general.variant_id);
        assert_ne!(
            different_source_same_bytes.lineage_sha256,
            general.lineage_sha256
        );
        assert!(
            service
                .build_mastering_comparison_set(vec![
                    general.variant_id.clone(),
                    different_source_same_bytes.variant_id,
                ])
                .is_err(),
            "same bytes from different source records are not one comparison lineage"
        );
        assert_eq!(processors.masters.load(Ordering::SeqCst), 3);
        let audio = service
            .read_mastering_variant_audio(&general.variant_id)
            .expect("verified mastering audio");
        assert_eq!(audio.sha256, general.artifact_closure.mastered.sha256);
        assert_eq!(audio.bytes.len(), 144_044);
        assert!(
            !audio
                .token
                .contains(&general.artifact_closure.mastered.relative_path)
        );

        let comparison = service
            .build_mastering_comparison_set(vec![
                general.variant_id.clone(),
                impact.variant_id.clone(),
            ])
            .expect("comparison set");
        assert!(comparison.human_promotion_required);
        assert!(!comparison.qualification_granted);
        let promotion_submission = SfxHumanPromotionSubmissionV1 {
            schema_version: SFX_POSTPRODUCTION_SCHEMA_VERSION.to_owned(),
            promotion_id: "promotion-full-01".to_owned(),
            revision: 1,
            reviewer_kind: "human".to_owned(),
            reviewer_id: "reviewer-01".to_owned(),
            comparison_variant_ids: comparison.variant_ids.clone(),
            comparison_set_sha256: comparison.comparison_set_sha256.clone(),
            selected_variant_id: impact.variant_id.clone(),
            notes: "explicit human choice".to_owned(),
            supersedes_promotion_sha256: None,
        };
        let promotion_handles: Vec<_> = (0..50)
            .map(|_| {
                let concurrent_service = service.clone();
                let concurrent_submission = promotion_submission.clone();
                std::thread::spawn(move || {
                    concurrent_service
                        .submit_human_promotion(concurrent_submission)
                        .expect("concurrent promotion replay")
                })
            })
            .collect();
        let promotion_results: Vec<_> = promotion_handles
            .into_iter()
            .map(|handle| handle.join().expect("concurrent promotion thread"))
            .collect();
        let promotion = promotion_results[0].clone();
        assert!(promotion_results.iter().all(|item| item == &promotion));
        assert_eq!(promotion.disposition, "source_development_selection");
        assert!(!promotion.qualification_granted);
        let superseding = service
            .submit_human_promotion(SfxHumanPromotionSubmissionV1 {
                revision: 2,
                selected_variant_id: general.variant_id,
                notes: "explicit human revision".to_owned(),
                supersedes_promotion_sha256: Some(promotion.promotion_sha256),
                ..promotion_submission
            })
            .expect("append-only human promotion revision");
        assert_eq!(superseding.submission.revision, 2);
        assert!(!superseding.qualification_granted);
        ValidatedProjectDocument::new(store.document.lock().expect("document").clone())
            .expect("restart validation");
    }
}
