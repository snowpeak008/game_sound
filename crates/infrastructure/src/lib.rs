#![doc = "Infrastructure adapters for storage, audio rendering and workers."]

pub mod ai_client;
pub mod ai_provider_store;
pub mod arrangement_route_resolver;
pub mod artifact_delivery;
pub mod audio_render;
pub mod audio_render_runner;
pub mod engine_worker;
pub mod generation_engine;
pub mod model_pack;
pub mod model_runtime;
pub mod music_arrangement_dispatcher;
pub mod project_document_store;
pub mod reference_use_policy;
pub mod runtime;
pub mod sfx_postproduction;
pub mod sfx_provider_adapter;
pub mod sfx_technical_qa;
pub mod system_interaction_asset_store;
pub mod waveform;
pub mod worker_protocol;

#[cfg(windows)]
pub mod process_supervisor;

/// A build-time dependency-direction smoke check.
#[must_use]
pub const fn configured_sample_rate_hz() -> u32 {
    timbre_application::project_sample_rate_hz()
}
