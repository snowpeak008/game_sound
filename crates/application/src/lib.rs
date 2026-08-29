#![doc = "Application use-case boundaries for Timbre."]

mod ai_provider;
mod app_info;
mod edit;
mod execution_admission;
mod expert_generation;
mod generation;
mod model_runtime;
mod music_arrangement;
mod music_generation_entry;
mod orchestration;
mod project_store;
mod route_capability;
mod route_overview;
mod sfx_candidate_review;
mod sfx_generation_entry;
mod sfx_postproduction;
mod sfx_production;
mod sfx_prompt_qualification;
mod sfx_qualification;
mod system_interaction_atomic_action_renderer;
mod system_interaction_candidate_pipeline;
mod system_interaction_candidate_renderer;
mod system_interaction_candidate_renderer_chip_retro_select;
mod system_interaction_candidate_renderer_clean_credential;
mod system_interaction_candidate_renderer_clean_service_link;
mod system_interaction_candidate_renderer_dry_toggle;
mod system_interaction_candidate_renderer_dry_toggle_over_center;
mod system_interaction_candidate_renderer_dry_toggle_radiating;
mod system_interaction_candidate_renderer_dry_toggle_snap;
mod system_interaction_candidate_renderer_polymer_dimple_select;
mod system_interaction_candidate_renderer_porcelain_point_select;
mod system_interaction_candidate_renderer_raster_logic_select;
mod system_interaction_candidate_review;
mod system_interaction_catalog_candidate_review;
mod system_interaction_causal_audibility;
mod system_interaction_event_score;
mod system_interaction_production_revision;
mod system_interaction_root_anchor_review;
mod system_interaction_root_comparison_review;
mod system_interaction_standard;
mod system_interaction_template;
mod system_interaction_template_v2;
mod translation_prompt;
mod waveform;

pub use ai_provider::{
    AiError, AiProvider, AiProviderError, AiProviderErrorCode, AiProviderService,
    AiProviderStorePort, AiProviderType, PromptWriterPort,
};
pub use app_info::{AppInfo, AppInfoError, AppService};
pub use edit::{
    AppliedEdit, AssetReadModel, ClipReadModel, EditCommand, EditCommandEnvelope,
    EditContentSnapshot, EditError, EditErrorCode, EditReadModel, EditSession, TrackReadModel,
};
pub use execution_admission::*;
pub use expert_generation::{
    ExpertGenerationError, ExpertGenerationService, PromptWriterText, select_ai_provider,
};
pub use generation::{
    CancelGeneration, EngineGenerationInput, EngineProgress, GenerateMusic, GenerateSfx,
    GenerationCancelToken, GenerationEngineError, GenerationEngineErrorKind, GenerationEnginePort,
    GenerationEngineRequest, GenerationEngineResult, GenerationError, GenerationJobKind,
    GenerationService, GetGenerationJob, GetProjectOverview, INSTRUMENT_LAYER_PRESETS,
    InstrumentLayer, JobError, JobId, JobResult, JobState, JobStatus, ListGenerationJobs,
    MusicGenerationParams, ProjectAssetOverview, ProjectOverview, SfxGenerationParams,
    SfxMasteringMetrics, SfxMasteringProfile, SfxMasteringReport,
};
pub use model_runtime::{
    MUSIC_MODEL_PACK_ID, ModelPackRuntimeState, ModelPackRuntimeStatus, ModelRuntimeCapability,
    ModelRuntimeError, ModelRuntimeErrorCode, ModelRuntimeMode, ModelRuntimeOverview,
    ModelRuntimePort, SOUND_EFFECTS_MODEL_PACK_ID,
};
pub use music_arrangement::*;
pub use music_generation_entry::*;
pub use orchestration::{
    ArtifactConflictPolicy, ArtifactDeliveryError, ArtifactDeliveryPort, ArtifactDeliveryRequest,
    CONTROLLER_OUTPUT_ROOT_ID, DeliveredArtifact, JobContext, MusicJobSubmission,
};
pub use project_store::{
    ProjectDocumentStoreCasOutcome, ProjectDocumentStoreError, ProjectDocumentStorePort,
    ValidatedProjectDocument,
};
pub use route_capability::*;
pub use route_overview::*;
pub use sfx_candidate_review::*;
pub use sfx_generation_entry::*;
pub use sfx_postproduction::*;
pub use sfx_production::*;
pub use sfx_prompt_qualification::*;
pub use sfx_qualification::*;
pub use system_interaction_atomic_action_renderer::*;
pub use system_interaction_candidate_pipeline::*;
pub use system_interaction_candidate_renderer::*;
pub use system_interaction_candidate_renderer_chip_retro_select::*;
pub use system_interaction_candidate_renderer_clean_credential::*;
pub use system_interaction_candidate_renderer_clean_service_link::*;
pub use system_interaction_candidate_renderer_dry_toggle::*;
pub use system_interaction_candidate_renderer_dry_toggle_over_center::*;
pub use system_interaction_candidate_renderer_dry_toggle_radiating::*;
pub use system_interaction_candidate_renderer_dry_toggle_snap::*;
pub use system_interaction_candidate_renderer_polymer_dimple_select::*;
pub use system_interaction_candidate_renderer_porcelain_point_select::*;
pub use system_interaction_candidate_renderer_raster_logic_select::*;
pub use system_interaction_candidate_review::*;
pub use system_interaction_catalog_candidate_review::*;
pub use system_interaction_causal_audibility::*;
pub use system_interaction_event_score::*;
pub use system_interaction_production_revision::*;
pub use system_interaction_root_anchor_review::*;
pub use system_interaction_root_comparison_review::*;
pub use system_interaction_standard::*;
pub use system_interaction_template::*;
#[doc(hidden)]
pub use system_interaction_template_v2::*;
pub use translation_prompt::PROMPT_WRITER_SYSTEM_PROMPT;
pub use waveform::{WaveformError, WaveformReadError, WaveformReaderPort, WaveformService};

/// Returns the sample rate enforced by application use cases.
#[must_use]
pub const fn project_sample_rate_hz() -> u32 {
    timbre_domain::PROJECT_SAMPLE_RATE_HZ
}
