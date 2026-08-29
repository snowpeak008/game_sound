//! Trusted, versioned music execution admission.
//!
//! This module owns the ordering that turns a validated internal arrangement request into a
//! durable *snapshot of the facts observed at admission time*.  The snapshot is never a
//! permanent permission: pre-spawn runs this same service again against current ModelPack,
//! ProjectDocument, rights/review, path, and media-hash state before a worker may start.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use timbre_domain::{AssetId, ProjectAssetKind, ProjectDocument};

use crate::{
    ArrangementRouteAssessmentV1, ArrangementRouteBlockerCode, ArrangementRouteRequestV1,
    ArrangementRouteResolverPort, CompiledArrangement, ModelRuntimeError, MusicArrangementError,
    MusicArrangementErrorCode, MusicGenerationRequestV2, ReferenceScope,
    arrangement_route_id_for_request_v1, canonical_sha256,
};

pub const MUSIC_EXECUTION_ADMISSION_SCHEMA_VERSION_V1: &str = "1.0.0";

/// Read-only identity facts extracted from a unique, authoritative ProjectDocument asset.
/// `relative_path` deliberately remains non-serializable and is supplied only to a trusted local
/// reference-policy adapter after rights/review and route admission succeed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReferenceAssetFactsV1 {
    asset_id: String,
    kind: ProjectAssetKind,
    relative_path: String,
    media_sha256: String,
    rights_record_id: String,
    project_mapping_fingerprint_sha256: String,
    project_revision: u64,
}

impl ReferenceAssetFactsV1 {
    /// Extracts trusted identity facts from one authoritative ProjectDocument mapping.  This does
    /// not touch the filesystem and is therefore safe to run before rights/review or route
    /// admission.
    pub fn from_project_document(
        document: &ProjectDocument,
        asset_id: &AssetId,
    ) -> Result<Self, String> {
        let asset = document.assets().get(asset_id).ok_or_else(|| {
            "reference asset is absent from the authoritative ProjectDocument".to_owned()
        })?;
        let project_mapping_fingerprint_sha256 = canonical_sha256(&ReferenceAssetIdentity {
            project_id: document.project_id().as_str(),
            asset_id: asset.asset_id().as_str(),
            kind: asset.kind(),
            relative_path: asset.relative_path(),
            media_sha256: asset.media_sha256(),
            rights_record_id: asset.rights_record_id().as_str(),
            sample_rate_hz: asset.sample_rate_hz(),
            channels: asset.channels(),
            frame_count: asset.frame_count(),
        })
        .map_err(|_| "reference asset identity cannot be canonicalized".to_owned())?;
        Ok(Self {
            asset_id: asset.asset_id().as_str().to_owned(),
            kind: asset.kind(),
            relative_path: asset.relative_path().to_owned(),
            media_sha256: asset.media_sha256().to_owned(),
            rights_record_id: asset.rights_record_id().as_str().to_owned(),
            project_mapping_fingerprint_sha256,
            project_revision: document.revision().get(),
        })
    }

    #[must_use]
    pub fn asset_id(&self) -> &str {
        &self.asset_id
    }

    #[must_use]
    pub const fn kind(&self) -> ProjectAssetKind {
        self.kind
    }

    /// A trusted infrastructure policy may use this only for its bounded local path check. It
    /// must never return or persist this string in a wire projection, error, or durable snapshot.
    #[must_use]
    pub fn relative_path(&self) -> &str {
        &self.relative_path
    }

    #[must_use]
    pub fn media_sha256(&self) -> &str {
        &self.media_sha256
    }

    #[must_use]
    pub fn rights_record_id(&self) -> &str {
        &self.rights_record_id
    }

    #[must_use]
    pub fn project_mapping_fingerprint_sha256(&self) -> &str {
        &self.project_mapping_fingerprint_sha256
    }

    #[must_use]
    pub const fn project_revision(&self) -> u64 {
        self.project_revision
    }
}

/// A trusted rights/review conclusion.  This small value contains only a stable review identity,
/// never license text, consent material, provider data, a file path, or audio content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReferenceRightsReviewV1 {
    pub schema_version: String,
    pub review_fingerprint_sha256: String,
}

impl ReferenceRightsReviewV1 {
    pub fn new(review_fingerprint_sha256: impl Into<String>) -> Result<Self, String> {
        let value = Self {
            schema_version: "1.0.0".to_owned(),
            review_fingerprint_sha256: review_fingerprint_sha256.into(),
        };
        value.validate()?;
        Ok(value)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != "1.0.0" || !is_lower_sha256(&self.review_fingerprint_sha256) {
            return Err(
                "reference rights/review identity is not a supported bounded closure".to_owned(),
            );
        }
        Ok(())
    }
}

/// Safe failure data returned by a local reference-policy adapter.  Application code binds it to
/// the validated request so typed errors retain route/profile/scope/reference metadata without
/// exposing local paths or rights contents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReferencePolicyFailureCode {
    RightsUnavailable,
    ScopeNotApproved,
    IntegrityMismatch,
    PathUnsafe,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReferencePolicyFailure {
    pub code: ReferencePolicyFailureCode,
    pub field: &'static str,
    pub guidance: String,
}

impl ReferencePolicyFailure {
    #[must_use]
    pub fn new(
        code: ReferencePolicyFailureCode,
        field: &'static str,
        guidance: impl Into<String>,
    ) -> Self {
        Self {
            code,
            field,
            guidance: guidance.into(),
        }
    }
}

/// Trusted local reference authority.  The split is deliberate: `admit_rights_and_review` is
/// prohibited from opening media, while `verify_path_and_hash` is reached only after route
/// admission proves that the requested scope can actually be honored.
pub trait ReferenceUsePolicyPort: Send + Sync {
    fn admit_rights_and_review(
        &self,
        asset: &ReferenceAssetFactsV1,
        scope: ReferenceScope,
    ) -> Result<ReferenceRightsReviewV1, ReferencePolicyFailure>;

    fn verify_path_and_hash(
        &self,
        asset: &ReferenceAssetFactsV1,
        scope: ReferenceScope,
        review: &ReferenceRightsReviewV1,
    ) -> Result<(), ReferencePolicyFailure>;
}

/// Conservative application-level fallback.  Production composition must install the dedicated
/// infrastructure policy; this fallback demonstrates the required fail-closed behavior when no
/// rights authority exists and, importantly, cannot open a file.
#[derive(Debug, Default)]
pub struct UnavailableReferenceUsePolicy;

impl ReferenceUsePolicyPort for UnavailableReferenceUsePolicy {
    fn admit_rights_and_review(
        &self,
        _asset: &ReferenceAssetFactsV1,
        _scope: ReferenceScope,
    ) -> Result<ReferenceRightsReviewV1, ReferencePolicyFailure> {
        Err(ReferencePolicyFailure::new(
            ReferencePolicyFailureCode::RightsUnavailable,
            "reference_use.rights_record_id",
            "trusted reference rights and review admission is unavailable",
        ))
    }

    fn verify_path_and_hash(
        &self,
        _asset: &ReferenceAssetFactsV1,
        _scope: ReferenceScope,
        _review: &ReferenceRightsReviewV1,
    ) -> Result<(), ReferencePolicyFailure> {
        Err(ReferencePolicyFailure::new(
            ReferencePolicyFailureCode::RightsUnavailable,
            "reference_use",
            "trusted reference rights and review admission is unavailable",
        ))
    }
}

/// Durable, private closure of the request's initial route and reference admission facts.  It
/// has an initial route assessment rather than an independently caller-set ready flag, and must
/// be revalidated live before every worker spawn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MusicExecutionAdmissionV1 {
    pub schema_version: String,
    pub route_assessment: ArrangementRouteAssessmentV1,
    pub reference_snapshot: ReferenceUseSnapshotV1,
}

impl MusicExecutionAdmissionV1 {
    pub fn validate_against(&self, request: &ArrangementRouteRequestV1) -> Result<(), String> {
        if self.schema_version != MUSIC_EXECUTION_ADMISSION_SCHEMA_VERSION_V1 {
            return Err("execution admission schema version is unsupported".to_owned());
        }
        self.route_assessment.validate_against_request(request)?;
        if !self.route_assessment.is_ready() {
            return Err(
                "persisted execution admission cannot contain a blocked initial route".to_owned(),
            );
        }
        self.reference_snapshot
            .validate_for(request.reference_scope)?;
        Ok(())
    }
}

/// Serializable, path-free reference identity.  `project_revision` records the initial document
/// observation but is not itself an authorization token: unrelated generation-ledger writes may
/// advance it before pre-spawn, so the comparable mapping fingerprint is the authority.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReferenceUseSnapshotV1 {
    pub schema_version: String,
    pub scope: ReferenceScope,
    pub asset_id: Option<String>,
    pub rights_record_id: Option<String>,
    pub media_sha256: Option<String>,
    pub review_fingerprint_sha256: Option<String>,
    pub project_mapping_fingerprint_sha256: String,
    pub project_revision: u64,
}

impl ReferenceUseSnapshotV1 {
    fn none(document: &ProjectDocument) -> Result<Self, MusicArrangementError> {
        let project_mapping_fingerprint_sha256 = canonical_sha256(&ReferenceNoneIdentity {
            project_id: document.project_id().as_str(),
            scope: ReferenceScope::None,
        })?;
        Ok(Self {
            schema_version: "1.0.0".to_owned(),
            scope: ReferenceScope::None,
            asset_id: None,
            rights_record_id: None,
            media_sha256: None,
            review_fingerprint_sha256: None,
            project_mapping_fingerprint_sha256,
            project_revision: document.revision().get(),
        })
    }

    fn from_asset(
        scope: ReferenceScope,
        asset: &ReferenceAssetFactsV1,
        review: &ReferenceRightsReviewV1,
    ) -> Self {
        Self {
            schema_version: "1.0.0".to_owned(),
            scope,
            asset_id: Some(asset.asset_id.clone()),
            rights_record_id: Some(asset.rights_record_id.clone()),
            media_sha256: Some(asset.media_sha256.clone()),
            review_fingerprint_sha256: Some(review.review_fingerprint_sha256.clone()),
            project_mapping_fingerprint_sha256: asset.project_mapping_fingerprint_sha256.clone(),
            project_revision: asset.project_revision,
        }
    }

    pub fn validate_for(&self, requested_scope: ReferenceScope) -> Result<(), String> {
        if self.schema_version != "1.0.0"
            || self.scope != requested_scope
            || !is_lower_sha256(&self.project_mapping_fingerprint_sha256)
        {
            return Err(
                "reference snapshot version, scope, or mapping identity is invalid".to_owned(),
            );
        }
        match self.scope {
            ReferenceScope::None
                if self.asset_id.is_none()
                    && self.rights_record_id.is_none()
                    && self.media_sha256.is_none()
                    && self.review_fingerprint_sha256.is_none() =>
            {
                Ok(())
            }
            ReferenceScope::None => {
                Err("reference none snapshot must be canonical and asset-free".to_owned())
            }
            _ if self.asset_id.as_deref().is_some_and(is_uuid)
                && self.rights_record_id.as_deref().is_some_and(is_uuid)
                && self.media_sha256.as_deref().is_some_and(is_lower_sha256)
                && self
                    .review_fingerprint_sha256
                    .as_deref()
                    .is_some_and(is_lower_sha256) =>
            {
                Ok(())
            }
            _ => Err(
                "non-none reference snapshot lacks a bounded asset/rights/hash/review closure"
                    .to_owned(),
            ),
        }
    }

    /// Compares authorization-relevant facts while intentionally not treating an unrelated
    /// ProjectDocument revision increment as a reference mutation.
    #[must_use]
    pub fn same_live_identity(&self, other: &Self) -> bool {
        self.schema_version == other.schema_version
            && self.scope == other.scope
            && self.asset_id == other.asset_id
            && self.rights_record_id == other.rights_record_id
            && self.media_sha256 == other.media_sha256
            && self.review_fingerprint_sha256 == other.review_fingerprint_sha256
            && self.project_mapping_fingerprint_sha256 == other.project_mapping_fingerprint_sha256
    }
}

#[derive(Serialize)]
#[serde(deny_unknown_fields)]
struct ReferenceNoneIdentity<'a> {
    project_id: &'a str,
    scope: ReferenceScope,
}

#[derive(Serialize)]
#[serde(deny_unknown_fields)]
struct ReferenceAssetIdentity<'a> {
    project_id: &'a str,
    asset_id: &'a str,
    kind: ProjectAssetKind,
    relative_path: &'a str,
    media_sha256: &'a str,
    rights_record_id: &'a str,
    sample_rate_hz: u32,
    channels: u8,
    frame_count: u64,
}

/// Wraps a local ModelPack error separately from a typed arrangement/reference rejection so the
/// entry facade can preserve existing ModelPack stable codes before any prompt, persistence, or
/// dispatcher action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MusicExecutionAdmissionError {
    ModelRuntime(ModelRuntimeError),
    Arrangement(MusicArrangementError),
}

/// Shared pre-submit/pre-spawn authority. Implementations must use the same live route and
/// reference semantics for both methods; a stored admission is only an immutable comparison
/// target, never an authorization bypass.
pub trait MusicExecutionAdmissionPort: Send + Sync {
    fn admit_pre_submit(
        &self,
        document: &ProjectDocument,
        request: &MusicGenerationRequestV2,
        compiled: &CompiledArrangement,
    ) -> Result<MusicExecutionAdmissionV1, MusicExecutionAdmissionError>;

    fn revalidate_pre_spawn(
        &self,
        document: &ProjectDocument,
        request: &MusicGenerationRequestV2,
        compiled: &CompiledArrangement,
        stored: &MusicExecutionAdmissionV1,
    ) -> Result<(), MusicExecutionAdmissionError>;
}

impl MusicExecutionAdmissionError {
    #[must_use]
    pub const fn stable_code(&self) -> &'static str {
        match self {
            Self::ModelRuntime(error) => error.stable_code(),
            Self::Arrangement(error) => error.stable_code(),
        }
    }
}

/// Application composition of the shared live route resolver and trusted local reference policy.
/// It is intentionally reusable at pre-submit and pre-spawn so their ordering and semantics
/// cannot drift.
#[derive(Clone)]
pub struct MusicExecutionAdmissionService {
    route_resolver: Arc<dyn ArrangementRouteResolverPort>,
    reference_policy: Arc<dyn ReferenceUsePolicyPort>,
}

impl std::fmt::Debug for MusicExecutionAdmissionService {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("MusicExecutionAdmissionService")
            .finish_non_exhaustive()
    }
}

impl MusicExecutionAdmissionService {
    #[must_use]
    pub fn new(
        route_resolver: Arc<dyn ArrangementRouteResolverPort>,
        reference_policy: Arc<dyn ReferenceUsePolicyPort>,
    ) -> Self {
        Self {
            route_resolver,
            reference_policy,
        }
    }

    /// Generates a fresh initial admission before Prompt Writer, durable CAS, or dispatcher.
    pub fn admit_pre_submit(
        &self,
        document: &ProjectDocument,
        request: &MusicGenerationRequestV2,
        compiled: &CompiledArrangement,
    ) -> Result<MusicExecutionAdmissionV1, MusicExecutionAdmissionError> {
        let (asset, review) = self.prepare_reference(document, request)?;
        let route_request = ArrangementRouteRequestV1::from_trusted_execution(
            request,
            &compiled.resolved_render_controls,
        )
        .map_err(|_| {
            MusicExecutionAdmissionError::Arrangement(MusicArrangementError::plan_invalid(
                request,
                "execution_route",
                "validated request cannot form the versioned execution route projection",
            ))
        })?;
        let route_assessment = self
            .route_resolver
            .resolve_current(&route_request)
            .map_err(MusicExecutionAdmissionError::ModelRuntime)?;
        route_assessment
            .validate_against_request(&route_request)
            .map_err(|_| {
                MusicExecutionAdmissionError::Arrangement(MusicArrangementError::route_unavailable(
                    request,
                    arrangement_route_id_for_request_v1(&route_request).as_str(),
                    "the current local route resolver returned an inconsistent dependency assessment",
                ))
            })?;
        if !route_assessment.is_ready() {
            return Err(MusicExecutionAdmissionError::Arrangement(route_rejection(
                request,
                &route_assessment,
            )));
        }
        let reference_snapshot = match (asset.as_ref(), review.as_ref()) {
            (None, None) => ReferenceUseSnapshotV1::none(document)
                .map_err(MusicExecutionAdmissionError::Arrangement)?,
            (Some(asset), Some(review)) => {
                // This is the first point at which an adapter may resolve/open a local media
                // path. Any rights/review or route failure above therefore has read count zero.
                self.reference_policy
                    .verify_path_and_hash(asset, request.reference_use.scope, review)
                    .map_err(|failure| {
                        MusicExecutionAdmissionError::Arrangement(reference_policy_rejection(
                            request, failure,
                        ))
                    })?;
                ReferenceUseSnapshotV1::from_asset(request.reference_use.scope, asset, review)
            }
            _ => {
                return Err(MusicExecutionAdmissionError::Arrangement(
                    MusicArrangementError::plan_invalid(
                        request,
                        "reference_use",
                        "reference policy returned an incomplete rights/review closure",
                    ),
                ));
            }
        };
        let admission = MusicExecutionAdmissionV1 {
            schema_version: MUSIC_EXECUTION_ADMISSION_SCHEMA_VERSION_V1.to_owned(),
            route_assessment,
            reference_snapshot,
        };
        admission.validate_against(&route_request).map_err(|_| {
            MusicExecutionAdmissionError::Arrangement(MusicArrangementError::plan_invalid(
                request,
                "execution_admission",
                "fresh execution admission is internally inconsistent",
            ))
        })?;
        Ok(admission)
    }

    /// Re-inspects live trusted state and requires it to close exactly with the immutable initial
    /// admission. Callers must never treat `stored` as a cached authorization.
    pub fn revalidate_pre_spawn(
        &self,
        document: &ProjectDocument,
        request: &MusicGenerationRequestV2,
        compiled: &CompiledArrangement,
        stored: &MusicExecutionAdmissionV1,
    ) -> Result<(), MusicExecutionAdmissionError> {
        let route_request = ArrangementRouteRequestV1::from_trusted_execution(
            request,
            &compiled.resolved_render_controls,
        )
        .map_err(|_| {
            MusicExecutionAdmissionError::Arrangement(MusicArrangementError::plan_invalid(
                request,
                "execution_route",
                "persisted execution projection cannot form the versioned route request",
            ))
        })?;
        stored.validate_against(&route_request).map_err(|_| {
            MusicExecutionAdmissionError::Arrangement(MusicArrangementError::route_unavailable(
                request,
                "unknown_or_legacy_execution_admission",
                "persisted execution admission is missing, unsupported, or inconsistent",
            ))
        })?;
        let fresh = self.admit_pre_submit(document, request, compiled)?;
        if fresh.route_assessment.route_id != stored.route_assessment.route_id
            || fresh.route_assessment.contract_version != stored.route_assessment.contract_version
            || fresh.route_assessment.resolver_version != stored.route_assessment.resolver_version
            || fresh.route_assessment.dependency_snapshot()
                != stored.route_assessment.dependency_snapshot()
            || fresh.route_assessment.dependency_fingerprint_sha256
                != stored.route_assessment.dependency_fingerprint_sha256
        {
            return Err(MusicExecutionAdmissionError::Arrangement(
                MusicArrangementError::route_unavailable(
                    request,
                    stored.route_assessment.route_id.as_str(),
                    "the current local ModelPack route closure no longer matches the durable admission",
                ),
            ));
        }
        if !stored
            .reference_snapshot
            .same_live_identity(&fresh.reference_snapshot)
        {
            return Err(MusicExecutionAdmissionError::Arrangement(
                MusicArrangementError::reference_failure(
                    request,
                    MusicArrangementErrorCode::ReferenceIntegrityMismatch,
                    "reference_use",
                    "the live ProjectDocument/reference identity no longer matches the durable admission",
                ),
            ));
        }
        Ok(())
    }

    fn prepare_reference(
        &self,
        document: &ProjectDocument,
        request: &MusicGenerationRequestV2,
    ) -> Result<
        (
            Option<ReferenceAssetFactsV1>,
            Option<ReferenceRightsReviewV1>,
        ),
        MusicExecutionAdmissionError,
    > {
        match (
            &request.reference_use.scope,
            &request.reference_use.asset_id,
        ) {
            (ReferenceScope::None, None) => Ok((None, None)),
            (ReferenceScope::None, Some(_)) => Err(MusicExecutionAdmissionError::Arrangement(
                MusicArrangementError::reference_failure(
                    request,
                    MusicArrangementErrorCode::ReferenceScopeNotApproved,
                    "reference_use.asset_id",
                    "reference_scope=none requires asset_id=null",
                ),
            )),
            (_, Some(raw_asset_id)) => {
                let asset_id = AssetId::parse(raw_asset_id).map_err(|_| {
                    MusicExecutionAdmissionError::Arrangement(
                        MusicArrangementError::reference_failure(
                            request,
                            MusicArrangementErrorCode::ReferenceAssetNotFound,
                            "reference_use.asset_id",
                            "reference asset_id is not a supported ProjectDocument asset identity",
                        ),
                    )
                })?;
                let Some(_asset) = document.assets().get(&asset_id) else {
                    return Err(MusicExecutionAdmissionError::Arrangement(
                        MusicArrangementError::reference_failure(
                            request,
                            MusicArrangementErrorCode::ReferenceAssetNotFound,
                            "reference_use.asset_id",
                            "reference asset is not present in the authoritative ProjectDocument",
                        ),
                    ));
                };
                let facts = ReferenceAssetFactsV1::from_project_document(document, &asset_id)
                    .map_err(|_| {
                        MusicExecutionAdmissionError::Arrangement(
                            MusicArrangementError::reference_failure(
                                request,
                                MusicArrangementErrorCode::ReferenceIntegrityMismatch,
                                "reference_use.asset_id",
                                "reference ProjectDocument identity cannot form a trusted admission closure",
                            ),
                        )
                    })?;
                let review = self
                    .reference_policy
                    .admit_rights_and_review(&facts, request.reference_use.scope)
                    .map_err(|failure| {
                        MusicExecutionAdmissionError::Arrangement(reference_policy_rejection(
                            request, failure,
                        ))
                    })?;
                review.validate().map_err(|_| {
                    MusicExecutionAdmissionError::Arrangement(
                        MusicArrangementError::reference_failure(
                            request,
                            MusicArrangementErrorCode::ReferenceScopeNotApproved,
                            "reference_use.review",
                            "trusted reference review evidence is invalid",
                        ),
                    )
                })?;
                Ok((Some(facts), Some(review)))
            }
            (_, None) => Err(MusicExecutionAdmissionError::Arrangement(
                MusicArrangementError::reference_failure(
                    request,
                    MusicArrangementErrorCode::ReferenceAssetNotFound,
                    "reference_use.asset_id",
                    "non-none reference scope requires a ProjectDocument asset",
                ),
            )),
        }
    }
}

impl MusicExecutionAdmissionPort for MusicExecutionAdmissionService {
    fn admit_pre_submit(
        &self,
        document: &ProjectDocument,
        request: &MusicGenerationRequestV2,
        compiled: &CompiledArrangement,
    ) -> Result<MusicExecutionAdmissionV1, MusicExecutionAdmissionError> {
        Self::admit_pre_submit(self, document, request, compiled)
    }

    fn revalidate_pre_spawn(
        &self,
        document: &ProjectDocument,
        request: &MusicGenerationRequestV2,
        compiled: &CompiledArrangement,
        stored: &MusicExecutionAdmissionV1,
    ) -> Result<(), MusicExecutionAdmissionError> {
        Self::revalidate_pre_spawn(self, document, request, compiled, stored)
    }
}

fn route_rejection(
    request: &MusicGenerationRequestV2,
    assessment: &ArrangementRouteAssessmentV1,
) -> MusicArrangementError {
    let guidance = assessment
        .blockers
        .first()
        .map(|blocker| blocker.guidance.as_str())
        .unwrap_or("the selected execution route is not currently available");
    if request.reference_use.scope != ReferenceScope::None
        && assessment
            .blockers
            .iter()
            .any(|blocker| blocker.code == ArrangementRouteBlockerCode::ReferenceRouteUnsupported)
    {
        let mut error = MusicArrangementError::reference_failure(
            request,
            MusicArrangementErrorCode::ReferenceRouteUnsupported,
            "reference_use.scope",
            guidance,
        );
        error.metadata.route = Some(assessment.route_id.as_str().to_owned());
        return error;
    }
    MusicArrangementError::route_unavailable(request, assessment.route_id.as_str(), guidance)
}

fn reference_policy_rejection(
    request: &MusicGenerationRequestV2,
    failure: ReferencePolicyFailure,
) -> MusicArrangementError {
    let code = match failure.code {
        ReferencePolicyFailureCode::RightsUnavailable => {
            MusicArrangementErrorCode::ReferenceRightsUnavailable
        }
        ReferencePolicyFailureCode::ScopeNotApproved => {
            MusicArrangementErrorCode::ReferenceScopeNotApproved
        }
        ReferencePolicyFailureCode::IntegrityMismatch => {
            MusicArrangementErrorCode::ReferenceIntegrityMismatch
        }
        ReferencePolicyFailureCode::PathUnsafe => MusicArrangementErrorCode::ReferencePathUnsafe,
    };
    MusicArrangementError::reference_failure(request, code, failure.field, failure.guidance)
}

fn is_lower_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
}

fn is_uuid(value: &str) -> bool {
    AssetId::parse(value).is_ok()
}
