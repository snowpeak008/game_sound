use std::{collections::HashSet, f64::consts::PI, sync::OnceLock};

use serde::Deserialize;

const SAMPLE_RATE_HZ: u32 = 48_000;
const OVERSAMPLE: usize = 2;
const STYLE_JSON: &str =
    include_str!("../../../schemas/sfx/qualification/system-interaction-style-runtime.v2.json");
const CANDIDATE_STYLE_JSON: &str = include_str!(
    "../../../schemas/sfx/qualification/system-interaction-style-candidate-runtime.v1.json"
);
const EVENT_JSON: &str =
    include_str!("../../../schemas/sfx/qualification/system-interaction-event-registry.v2.json");
const PACING_AUTHORITY_JSON: &str = include_str!(
    "../../../schemas/sfx/qualification/system-interaction-role-class-pacing-authority.v1.json"
);

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StyleRegistry {
    schema_version: String,
    registry_version: String,
    source_registry_payload_sha256: String,
    profile_count: usize,
    profiles: Vec<StyleProfile>,
    qualification_granted: bool,
    #[serde(default)]
    production_exposure_allowed: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StyleProfile {
    style_id: String,
    archetype_id: String,
    controls: StyleControls,
    source_profile_fingerprint: String,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct StyleControls {
    brightness_milli: u32,
    transient_hardness_milli: u32,
    attack_ms: u32,
    decay_ms: u32,
    modulation_depth_milli: u32,
    stereo_width_milli: u32,
    tail_ms: u32,
    saturation_milli: u32,
    texture_milli: u32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct EventRegistry {
    schema_version: String,
    registry_version: String,
    event_count: usize,
    events: Vec<EventSpec>,
    qualification_granted: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct EventSpec {
    event_id: String,
    label_zh: String,
    semantic_material: SemanticMaterial,
    intensity_class: IntensityClass,
    target_ms: u32,
    target_peak_dbfs: f64,
    expected_onset_count: usize,
    direction: Direction,
    pulses: Vec<PulseSpec>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum SemanticMaterial {
    TonalGesture,
    AirEdgeTouch,
    TactilePress,
    SwitchLatch,
    PanelMotion,
    ProgressStep,
    DestructiveDissolve,
    BlockedReturn,
    RewardBloom,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum IntensityClass {
    Subtle,
    Normal,
    Firm,
    Attention,
    Reward,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Direction {
    Rising,
    Falling,
    Steady,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct PulseSpec {
    start_ms: u32,
    duration_ms: u32,
    start_hz: f64,
    end_hz: f64,
    amplitude_milli: u32,
}

#[derive(Debug, Clone)]
pub struct SystemInteractionV2RenderedAudio {
    pub event_id: String,
    pub style_id: String,
    pub label_zh: String,
    pub target_peak_dbfs: f64,
    pub expected_onset_count: usize,
    pub direction: String,
    pub style_fingerprint: String,
    pub wav_bytes: Vec<u8>,
    pub frames: usize,
}

#[derive(Debug, Clone)]
pub struct SystemInteractionSonicFamilyCandidateRenderedAudio {
    pub event_id: String,
    pub family_id: String,
    pub family_fingerprint_sha256: String,
    pub event_structure_id: String,
    pub shared_dimension_ids: [String; 5],
    pub wav_bytes: Vec<u8>,
    pub frames: usize,
}

#[derive(Debug, Clone)]
pub struct SystemInteractionRoleRepairRenderedAudio {
    pub event_id: String,
    pub family_id: String,
    pub family_fingerprint_sha256: String,
    pub event_structure_id: String,
    pub production_audio_sha256: String,
    pub production_activity_regions_ms: Vec<[u32; 2]>,
    pub candidate_activity_regions_ms: Vec<[u32; 2]>,
    pub shared_dimension_ids: [String; 5],
    pub wav_bytes: Vec<u8>,
    pub frames: usize,
}

#[derive(Debug, Clone)]
pub struct SystemInteractionPacingRepairRenderedAudio {
    pub event_id: String,
    pub source_family_id: String,
    pub source_family_fingerprint_sha256: String,
    pub pacing_profile_id: String,
    pub pacing_profile_fingerprint_sha256: String,
    pub event_structure_id: String,
    pub source_audio_sha256: String,
    pub source_activity_regions_ms: Vec<[u32; 2]>,
    pub target_activity_regions_ms: Vec<[u32; 2]>,
    pub candidate_activity_regions_ms: Vec<[u32; 2]>,
    pub active_ratio_permille: u32,
    pub wav_bytes: Vec<u8>,
    pub frames: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemInteractionPacingAuthorityDecision {
    pub event_id: String,
    pub role_class: String,
    pub status: String,
    pub production_pacing_allowed: bool,
    pub active_ratio_permille: Option<u32>,
    pub lower_bound_permille: Option<u32>,
    pub upper_bound_permille: Option<u32>,
    pub target_activity_regions_ms: Vec<[u32; 2]>,
    pub candidate_audio_sha256: Option<String>,
    pub human_response_sha256: String,
}

#[derive(Debug, Clone)]
pub struct SystemInteractionStyleFunctionRenderedAudio {
    pub event_id: String,
    pub style_id: String,
    pub archetype_id: String,
    pub content_profile_id: String,
    pub content_profile_fingerprint_sha256: String,
    pub event_structure_id: String,
    pub planned_activity_regions_ms: Vec<[u32; 2]>,
    pub candidate_activity_regions_ms: Vec<[u32; 2]>,
    pub expected_onset_count: usize,
    pub target_peak_dbfs: f64,
    pub wav_bytes: Vec<u8>,
    pub frames: usize,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct PacingAuthorityRegistry {
    schema_version: String,
    authority_id: String,
    batch46_automatic_analysis_sha256: String,
    batch46_review_manifest_sha256: String,
    batch46_human_response_sha256: String,
    global_active_ratio_rule_granted: bool,
    machine_metrics_can_promote: bool,
    roles: Vec<PacingRoleAuthority>,
    qualification_granted_for_unlisted_events: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct PacingRoleAuthority {
    role_class: String,
    event_ids: Vec<String>,
    status: String,
    anchor_event_id: Option<String>,
    active_ratio_permille: Option<u32>,
    lower_bound_permille: Option<u32>,
    upper_bound_permille: Option<u32>,
    target_activity_regions_ms: Vec<[u32; 2]>,
    production_pacing_allowed: bool,
    candidate_bindings: Vec<PacingCandidateBinding>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct PacingCandidateBinding {
    event_id: String,
    audio_sha256: String,
}

static STYLES: OnceLock<Result<StyleRegistry, String>> = OnceLock::new();
static CANDIDATE_STYLES: OnceLock<Result<StyleRegistry, String>> = OnceLock::new();
static EVENTS: OnceLock<Result<EventRegistry, String>> = OnceLock::new();
static PACING_AUTHORITY: OnceLock<Result<PacingAuthorityRegistry, String>> = OnceLock::new();

fn style_registry() -> Result<&'static StyleRegistry, String> {
    STYLES
        .get_or_init(|| parse_style_registry(STYLE_JSON, "system-interaction-style-runtime-v2", 16))
        .as_ref()
        .map_err(Clone::clone)
}

fn candidate_style_registry() -> Result<&'static StyleRegistry, String> {
    CANDIDATE_STYLES
        .get_or_init(|| {
            parse_style_registry(
                CANDIDATE_STYLE_JSON,
                "system-interaction-style-candidate-runtime-v1",
                128,
            )
        })
        .as_ref()
        .map_err(Clone::clone)
}

fn event_registry() -> Result<&'static EventRegistry, String> {
    EVENTS
        .get_or_init(|| parse_event_registry(EVENT_JSON))
        .as_ref()
        .map_err(Clone::clone)
}

fn pacing_authority() -> Result<&'static PacingAuthorityRegistry, String> {
    PACING_AUTHORITY
        .get_or_init(|| parse_pacing_authority(PACING_AUTHORITY_JSON))
        .as_ref()
        .map_err(Clone::clone)
}

fn parse_pacing_authority(json: &str) -> Result<PacingAuthorityRegistry, String> {
    let authority: PacingAuthorityRegistry =
        serde_json::from_str(json).map_err(|error| format!("pacing authority invalid: {error}"))?;
    if authority.schema_version != "1.0.0"
        || authority.authority_id != "system-interaction-role-class-pacing-authority-v1"
        || authority.batch46_automatic_analysis_sha256
            != "9eec42097afeba37840e58edd4adff612091bee4958510374185def906ad19ed"
        || authority.batch46_review_manifest_sha256
            != "7e98e47bae9f416a7f89ec2ced01738f15c032d34b637530a7407c08bb3479a0"
        || authority.batch46_human_response_sha256
            != "535015a96fdf89683e73b0cb91233ca4139db7527f6ce835189e277444acaea8"
        || authority.global_active_ratio_rule_granted
        || authority.machine_metrics_can_promote
        || authority.qualification_granted_for_unlisted_events
        || authority.roles.len() != 4
    {
        return Err("pacing authority identity or promotion boundary drift".to_owned());
    }
    let expected = [
        (
            "binary_state_change_v1",
            &["toggle_on", "toggle_off"][..],
            "human_anchor_with_strict_direction_mirror",
            Some("toggle_on"),
            Some(559),
            None,
            None,
            &[[20, 120], [165, 300]][..],
            true,
            &[
                (
                    "toggle_on",
                    "6d3aaacb06a1812a9a3672fbc2478d249ab04e4158aa881c7f29921993d448e9",
                ),
                (
                    "toggle_off",
                    "04157b4ac3dff483935937b710e85ce11ab39a2d1714919afaef6f8b787cf287",
                ),
            ][..],
        ),
        (
            "micro_touch_v1",
            &["hover"][..],
            "human_qualified",
            Some("hover"),
            Some(555),
            None,
            None,
            &[[20, 120]][..],
            true,
            &[(
                "hover",
                "a6f3303b0c2f66319934207f36e321165933ae1c8683121923aade83357c28c8",
            )][..],
        ),
        (
            "discrete_progress_v1",
            &["progress_increment"][..],
            "blocked_no_direct_anchor",
            None,
            None,
            Some(305),
            Some(583),
            &[][..],
            false,
            &[][..],
        ),
        (
            "multi_stage_transition_v1",
            &["workflow_step_advanced"][..],
            "blocked_bounded_only",
            None,
            None,
            Some(340),
            Some(597),
            &[][..],
            false,
            &[][..],
        ),
    ];
    for (role, expected) in authority.roles.iter().zip(expected) {
        let (
            role_class,
            event_ids,
            status,
            anchor,
            ratio,
            lower,
            upper,
            regions,
            allowed,
            bindings,
        ) = expected;
        if role.role_class != role_class
            || role
                .event_ids
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
                != event_ids
            || role.status != status
            || role.anchor_event_id.as_deref() != anchor
            || role.active_ratio_permille != ratio
            || role.lower_bound_permille != lower
            || role.upper_bound_permille != upper
            || role.target_activity_regions_ms != regions
            || role.production_pacing_allowed != allowed
            || role.candidate_bindings.len() != bindings.len()
            || !role
                .candidate_bindings
                .iter()
                .zip(bindings)
                .all(|(actual, expected)| {
                    actual.event_id == expected.0 && actual.audio_sha256 == expected.1
                })
        {
            return Err(format!("pacing role authority drift for {role_class}"));
        }
    }
    Ok(authority)
}

pub fn system_interaction_pacing_authority(
    event_id: &str,
) -> Result<SystemInteractionPacingAuthorityDecision, String> {
    let authority = pacing_authority()?;
    let role = authority
        .roles
        .iter()
        .find(|role| role.event_ids.iter().any(|candidate| candidate == event_id))
        .ok_or_else(|| "event has no role-class pacing authority".to_owned())?;
    let candidate_audio_sha256 = role
        .candidate_bindings
        .iter()
        .find(|binding| binding.event_id == event_id)
        .map(|binding| binding.audio_sha256.clone());
    if role.production_pacing_allowed != candidate_audio_sha256.is_some() {
        return Err(
            "pacing production permission is not bound to exact candidate bytes".to_owned(),
        );
    }
    Ok(SystemInteractionPacingAuthorityDecision {
        event_id: event_id.to_owned(),
        role_class: role.role_class.clone(),
        status: role.status.clone(),
        production_pacing_allowed: role.production_pacing_allowed,
        active_ratio_permille: role.active_ratio_permille,
        lower_bound_permille: role.lower_bound_permille,
        upper_bound_permille: role.upper_bound_permille,
        target_activity_regions_ms: role.target_activity_regions_ms.clone(),
        candidate_audio_sha256,
        human_response_sha256: authority.batch46_human_response_sha256.clone(),
    })
}

fn parse_style_registry(
    text: &str,
    expected_version: &str,
    expected_profile_count: usize,
) -> Result<StyleRegistry, String> {
    let registry: StyleRegistry = serde_json::from_str(text).map_err(|error| error.to_string())?;
    if registry.schema_version != "1.0.0"
        || registry.registry_version != expected_version
        || registry.source_registry_payload_sha256
            != "dd736db8174550479e0582182b019254fb51c1ff5284b662fa98005f4b9a2774"
        || registry.profile_count != expected_profile_count
        || registry.profiles.len() != expected_profile_count
        || registry.qualification_granted
        || registry.production_exposure_allowed
    {
        return Err("style runtime registry identity or denominator drift".to_owned());
    }
    let mut ids = HashSet::new();
    let mut fingerprints = HashSet::new();
    for profile in &registry.profiles {
        if !ids.insert(profile.style_id.as_str())
            || !fingerprints.insert(profile.source_profile_fingerprint.as_str())
            || profile.source_profile_fingerprint.len() != 64
            || !profile
                .source_profile_fingerprint
                .bytes()
                .all(|value| value.is_ascii_hexdigit())
            || Archetype::from_id(&profile.archetype_id).is_none()
            || !profile
                .style_id
                .starts_with(&format!("{}--", profile.archetype_id))
            || !valid_controls(profile.controls)
        {
            return Err("style runtime profile invalid or duplicated".to_owned());
        }
    }
    Ok(registry)
}

fn valid_controls(value: StyleControls) -> bool {
    (40..=960).contains(&value.brightness_milli)
        && (40..=960).contains(&value.transient_hardness_milli)
        && (1..=60).contains(&value.attack_ms)
        && (35..=360).contains(&value.decay_ms)
        && value.modulation_depth_milli <= 950
        && value.stereo_width_milli <= 900
        && (5..=520).contains(&value.tail_ms)
        && value.saturation_milli <= 900
        && value.texture_milli <= 950
}

fn parse_event_registry(text: &str) -> Result<EventRegistry, String> {
    let registry: EventRegistry = serde_json::from_str(text).map_err(|error| error.to_string())?;
    if registry.schema_version != "1.0.0"
        || registry.registry_version != "system-interaction-event-registry-v2"
        || registry.event_count != 14
        || registry.events.len() != 14
        || registry.qualification_granted
    {
        return Err("event registry identity or denominator drift".to_owned());
    }
    let mut ids = HashSet::new();
    for event in &registry.events {
        if !ids.insert(event.event_id.as_str())
            || event.label_zh.trim().is_empty()
            || !(300..=1_500).contains(&event.target_ms)
            || !(-13.0..=-8.0).contains(&event.target_peak_dbfs)
            || event.pulses.is_empty()
            || event.pulses.len() > 4
            || event.expected_onset_count != event.pulses.len()
        {
            return Err("event registry item invalid or duplicated".to_owned());
        }
        let mut previous = None;
        for pulse in &event.pulses {
            if previous.is_some_and(|value| pulse.start_ms <= value)
                || !(40..=350).contains(&pulse.duration_ms)
                || !(120.0..=1_100.0).contains(&pulse.start_hz)
                || !(120.0..=1_100.0).contains(&pulse.end_hz)
                || !(250..=700).contains(&pulse.amplitude_milli)
                || pulse.start_ms + pulse.duration_ms > event.target_ms - 100
            {
                return Err("event pulse invalid".to_owned());
            }
            previous = Some(pulse.start_ms);
        }
        let intensity_ok = match event.intensity_class {
            IntensityClass::Subtle => event.target_peak_dbfs <= -12.0,
            IntensityClass::Normal => event.target_peak_dbfs <= -9.0,
            IntensityClass::Firm | IntensityClass::Attention | IntensityClass::Reward => {
                event.target_peak_dbfs <= -8.0
            }
        };
        if !intensity_ok {
            return Err("event intensity and peak disagree".to_owned());
        }
    }
    Ok(registry)
}

#[doc(hidden)]
pub fn validate_system_interaction_v2_registries() -> Result<(), String> {
    style_registry()?;
    event_registry()?;
    Ok(())
}

#[doc(hidden)]
pub fn validate_system_interaction_palette_candidate_registry() -> Result<(), String> {
    let registry = candidate_style_registry()?;
    let balanced_count = registry
        .profiles
        .iter()
        .filter(|profile| profile.style_id.ends_with("--balanced"))
        .count();
    if balanced_count != 16 {
        return Err("candidate balanced denominator drift".to_owned());
    }
    Ok(())
}

#[doc(hidden)]
pub fn system_interaction_v2_event_ids() -> Result<Vec<String>, String> {
    Ok(event_registry()?
        .events
        .iter()
        .map(|event| event.event_id.clone())
        .collect())
}

#[doc(hidden)]
pub fn system_interaction_v2_style_ids() -> Result<Vec<String>, String> {
    Ok(style_registry()?
        .profiles
        .iter()
        .map(|profile| profile.style_id.clone())
        .collect())
}

#[doc(hidden)]
pub fn system_interaction_palette_candidate_style_ids() -> Result<Vec<String>, String> {
    Ok(candidate_style_registry()?
        .profiles
        .iter()
        .map(|profile| profile.style_id.clone())
        .collect())
}

#[doc(hidden)]
pub fn render_system_interaction_v2(
    event_id: &str,
    style_id: &str,
) -> Result<SystemInteractionV2RenderedAudio, String> {
    render_system_interaction_with_styles(event_id, style_id, style_registry()?)
}

#[doc(hidden)]
pub fn render_system_interaction_palette_candidate(
    event_id: &str,
    style_id: &str,
) -> Result<SystemInteractionV2RenderedAudio, String> {
    render_system_interaction_with_styles(event_id, style_id, candidate_style_registry()?)
}

#[doc(hidden)]
pub fn render_system_interaction_sonic_family_candidate(
    event_id: &str,
    family_id: &str,
) -> Result<SystemInteractionSonicFamilyCandidateRenderedAudio, String> {
    let event = sonic_family_candidate_event(event_id)?;
    let family = SonicFamilyCandidate::from_id(family_id)
        .ok_or_else(|| "unknown sonic family candidate".to_owned())?;
    let (left, right) = render_samples(&event, family.controls, family.archetype)?;
    let frames = left.len();
    Ok(SystemInteractionSonicFamilyCandidateRenderedAudio {
        event_id: event_id.to_owned(),
        family_id: family.id.to_owned(),
        family_fingerprint_sha256: crate::music_arrangement::sha256_hex(
            family.fingerprint_source.as_bytes(),
        ),
        event_structure_id: event_structure_id(event_id)?.to_owned(),
        shared_dimension_ids: family.shared_dimension_ids.map(str::to_owned),
        wav_bytes: encode_pcm24_stereo_wav(&left, &right),
        frames,
    })
}

#[doc(hidden)]
pub fn render_system_interaction_role_repair_candidate(
    event_id: &str,
) -> Result<SystemInteractionRoleRepairRenderedAudio, String> {
    let repair = role_repair_spec(event_id)?;
    let family = SonicFamilyCandidate::CLEAR_RESONANT;
    let (mut left, mut right) = render_samples(&repair.event, family.controls, family.archetype)?;
    apply_role_activity_gate(&mut left, repair.production_activity_regions_ms);
    apply_role_activity_gate(&mut right, repair.production_activity_regions_ms);
    let candidate_activity_regions_ms = detect_activity_regions_ms(&left, &right);
    if candidate_activity_regions_ms.len() != repair.production_activity_regions_ms.len()
        || !candidate_activity_regions_ms
            .iter()
            .zip(repair.production_activity_regions_ms)
            .all(|(candidate, production)| {
                candidate[0].abs_diff(production[0]) <= 15
                    && candidate[1].abs_diff(production[1]) <= 30
            })
    {
        return Err(format!(
            "role repair activity timeline drift for {event_id}: {candidate_activity_regions_ms:?}"
        ));
    }
    let frames = left.len();
    Ok(SystemInteractionRoleRepairRenderedAudio {
        event_id: event_id.to_owned(),
        family_id: family.id.to_owned(),
        family_fingerprint_sha256: crate::music_arrangement::sha256_hex(
            family.fingerprint_source.as_bytes(),
        ),
        event_structure_id: repair.event_structure_id.to_owned(),
        production_audio_sha256: repair.production_audio_sha256.to_owned(),
        production_activity_regions_ms: repair.production_activity_regions_ms.to_vec(),
        candidate_activity_regions_ms,
        shared_dimension_ids: family.shared_dimension_ids.map(str::to_owned),
        wav_bytes: encode_pcm24_stereo_wav(&left, &right),
        frames,
    })
}

#[doc(hidden)]
pub fn render_system_interaction_pacing_repair_candidate(
    event_id: &str,
) -> Result<SystemInteractionPacingRepairRenderedAudio, String> {
    let repair = pacing_repair_spec(event_id)?;
    let family = SonicFamilyCandidate::CLEAR_RESONANT;
    let mut pacing_controls = family.controls;
    pacing_controls.decay_ms = 260;
    pacing_controls.tail_ms = 110;
    let (mut left, mut right) = render_samples(&repair.event, pacing_controls, family.archetype)?;
    apply_role_activity_gate(&mut left, repair.target_activity_regions_ms);
    apply_role_activity_gate(&mut right, repair.target_activity_regions_ms);
    let candidate_activity_regions_ms = detect_activity_regions_ms(&left, &right);
    if candidate_activity_regions_ms.len() != repair.target_activity_regions_ms.len()
        || !candidate_activity_regions_ms
            .iter()
            .zip(repair.target_activity_regions_ms)
            .all(|(candidate, target)| {
                candidate[0].abs_diff(target[0]) <= 15 && candidate[1].abs_diff(target[1]) <= 30
            })
    {
        return Err(format!(
            "pacing repair activity timeline drift for {event_id}: {candidate_activity_regions_ms:?}"
        ));
    }
    let active_ms = repair
        .target_activity_regions_ms
        .iter()
        .map(|region| region[1] - region[0])
        .sum::<u32>();
    let active_ratio_permille = active_ms * 1_000 / repair.event.target_ms;
    if active_ratio_permille < 550 {
        return Err(format!(
            "pacing repair active ratio below 55 percent for {event_id}"
        ));
    }
    let frames = left.len();
    let pacing_fingerprint_source = format!(
        "perceptible-standard-v1|{}|{}|260|110|{:?}",
        family.id, family.fingerprint_source, repair.target_activity_regions_ms
    );
    Ok(SystemInteractionPacingRepairRenderedAudio {
        event_id: event_id.to_owned(),
        source_family_id: family.id.to_owned(),
        source_family_fingerprint_sha256: crate::music_arrangement::sha256_hex(
            family.fingerprint_source.as_bytes(),
        ),
        pacing_profile_id: "perceptible-standard-v1".to_owned(),
        pacing_profile_fingerprint_sha256: crate::music_arrangement::sha256_hex(
            pacing_fingerprint_source.as_bytes(),
        ),
        event_structure_id: repair.event_structure_id.to_owned(),
        source_audio_sha256: repair.source_audio_sha256.to_owned(),
        source_activity_regions_ms: repair.source_activity_regions_ms.to_vec(),
        target_activity_regions_ms: repair.target_activity_regions_ms.to_vec(),
        candidate_activity_regions_ms,
        active_ratio_permille,
        wav_bytes: encode_pcm24_stereo_wav(&left, &right),
        frames,
    })
}

#[doc(hidden)]
pub fn render_system_interaction_style_function_candidate(
    style_id: &str,
    event_id: &str,
) -> Result<SystemInteractionStyleFunctionRenderedAudio, String> {
    let style = style_registry()?
        .profiles
        .iter()
        .find(|profile| profile.style_id == style_id)
        .ok_or_else(|| "unknown system interaction style".to_owned())?;
    let spec = style_function_spec(style_id, event_id)?;
    let archetype = Archetype::from_id(&style.archetype_id)
        .ok_or_else(|| "unknown style archetype".to_owned())?;
    let (mut left, mut right) = render_samples(&spec.event, style.controls, archetype)?;
    apply_role_activity_gate(&mut left, spec.planned_activity_regions_ms);
    apply_role_activity_gate(&mut right, spec.planned_activity_regions_ms);
    let candidate_activity_regions_ms = detect_activity_regions_ms(&left, &right);
    if candidate_activity_regions_ms.len() != spec.event.expected_onset_count
        || !candidate_activity_regions_ms
            .iter()
            .zip(spec.planned_activity_regions_ms)
            .all(|(candidate, planned)| {
                candidate[0].abs_diff(planned[0]) <= 15
                    && candidate[1] <= planned[1] + 5
                    && candidate[1].saturating_sub(candidate[0]) >= 25
            })
    {
        return Err(format!(
            "style-function activity topology drift for {style_id}/{event_id}: {candidate_activity_regions_ms:?}"
        ));
    }
    let fingerprint_source = format!(
        "{}|{}|{}|{}|{:?}",
        style_id,
        event_id,
        spec.content_profile_id,
        spec.event_structure_id,
        spec.planned_activity_regions_ms
    );
    let frames = left.len();
    Ok(SystemInteractionStyleFunctionRenderedAudio {
        event_id: event_id.to_owned(),
        style_id: style_id.to_owned(),
        archetype_id: style.archetype_id.clone(),
        content_profile_id: spec.content_profile_id.to_owned(),
        content_profile_fingerprint_sha256: crate::music_arrangement::sha256_hex(
            fingerprint_source.as_bytes(),
        ),
        event_structure_id: spec.event_structure_id.to_owned(),
        planned_activity_regions_ms: spec.planned_activity_regions_ms.to_vec(),
        candidate_activity_regions_ms,
        expected_onset_count: spec.event.expected_onset_count,
        target_peak_dbfs: spec.event.target_peak_dbfs,
        wav_bytes: encode_pcm24_stereo_wav(&left, &right),
        frames,
    })
}

struct RoleRepairSpec {
    event: EventSpec,
    event_structure_id: &'static str,
    production_audio_sha256: &'static str,
    production_activity_regions_ms: &'static [[u32; 2]],
}

fn role_repair_spec(event_id: &str) -> Result<RoleRepairSpec, String> {
    let (event, event_structure_id, production_audio_sha256, production_activity_regions_ms) =
        match event_id {
            "toggle_on" => (
                role_event(
                    event_id,
                    420,
                    -11.0,
                    vec![
                        pulse(22, 58, 330.0, 365.0, 360),
                        pulse(128, 62, 380.0, 525.0, 520),
                    ],
                ),
                "contact-rise-land-v1",
                "8ee8be902aeadb7ef9cd85741907dbd2f9120f3b3f6a8b674034555b7af10d6e",
                &[[20, 80], [125, 190]][..],
            ),
            "toggle_off" => (
                role_event(
                    event_id,
                    420,
                    -11.5,
                    vec![
                        pulse(22, 58, 515.0, 470.0, 360),
                        pulse(128, 62, 430.0, 305.0, 500),
                    ],
                ),
                "contact-fall-land-v1",
                "1537ae91c5a2295a0cb4f885e70a6e37d247d3081804d5d9673b2e598698c6e4",
                &[[20, 80], [125, 190]][..],
            ),
            "hover" => (
                role_event(event_id, 180, -17.0, vec![pulse(22, 30, 520.0, 565.0, 330)]),
                "single-soft-touch-v1",
                "7fa68ef164a8d74bb4c323824a43c06b2075ea6d4a28f77186d13d8035223080",
                &[[20, 50]][..],
            ),
            "progress_increment" => (
                role_event(
                    event_id,
                    360,
                    -13.5,
                    vec![
                        pulse(45, 60, 340.0, 410.0, 360),
                        pulse(168, 50, 440.0, 480.0, 400),
                    ],
                ),
                "small-step-land-v1",
                "778cefb3d4efb6e95b254bda9b5c9d8ebced3afa49fe6bffea73b32868ad9d88",
                &[[45, 105], [165, 215]][..],
            ),
            "workflow_step_advanced" => (
                role_event(
                    event_id,
                    720,
                    -11.0,
                    vec![
                        pulse(110, 155, 285.0, 430.0, 430),
                        pulse(362, 88, 315.0, 270.0, 520),
                    ],
                ),
                "advance-gap-new-position-v1",
                "72e3a374202c662660051b36dcd0c036d4a9df6a10ec4a1fbce4a2165a35fddb",
                &[[110, 265], [360, 450]][..],
            ),
            _ => return Err("event is outside the Batch 45 role repair scope".to_owned()),
        };
    Ok(RoleRepairSpec {
        event,
        event_structure_id,
        production_audio_sha256,
        production_activity_regions_ms,
    })
}

struct PacingRepairSpec {
    event: EventSpec,
    event_structure_id: &'static str,
    source_audio_sha256: &'static str,
    source_activity_regions_ms: &'static [[u32; 2]],
    target_activity_regions_ms: &'static [[u32; 2]],
}

fn pacing_repair_spec(event_id: &str) -> Result<PacingRepairSpec, String> {
    let (event, event_structure_id, source_audio_sha256, source_regions, target_regions) =
        match event_id {
            "toggle_on" => (
                role_event(
                    event_id,
                    420,
                    -11.0,
                    vec![
                        pulse(22, 96, 330.0, 365.0, 360),
                        pulse(167, 131, 380.0, 525.0, 520),
                    ],
                ),
                "contact-rise-land-v1",
                "cf45b32101c14908392f47954b8ec83546c653bc94d1e9a851c130b2c3550789",
                &[[20, 80], [125, 190]][..],
                &[[20, 120], [165, 300]][..],
            ),
            "toggle_off" => (
                role_event(
                    event_id,
                    420,
                    -11.5,
                    vec![
                        pulse(22, 96, 515.0, 470.0, 360),
                        pulse(167, 131, 430.0, 305.0, 500),
                    ],
                ),
                "contact-fall-land-v1",
                "e9f6ebc0f42d57322ac9af9ca21df16ce4920319a347e127e671f92780d1eaaf",
                &[[20, 80], [125, 190]][..],
                &[[20, 120], [165, 300]][..],
            ),
            "hover" => (
                role_event(event_id, 180, -17.0, vec![pulse(22, 96, 520.0, 565.0, 330)]),
                "single-soft-touch-v1",
                "ff05154b8d0a8d7e04fd3b2532d62f4f86ad1f4f8adfb1a46dec5ee1aba7c7e5",
                &[[20, 50]][..],
                &[[20, 120]][..],
            ),
            "progress_increment" => (
                role_event(
                    event_id,
                    360,
                    -13.5,
                    vec![
                        pulse(47, 96, 340.0, 410.0, 360),
                        pulse(192, 106, 440.0, 480.0, 400),
                    ],
                ),
                "small-step-land-v1",
                "bbc3d0b325849e25b9a9b61481a6822b63014184955070c87296cda229217172",
                &[[45, 105], [165, 215]][..],
                &[[45, 145], [190, 300]][..],
            ),
            "workflow_step_advanced" => (
                role_event(
                    event_id,
                    720,
                    -11.0,
                    vec![
                        pulse(112, 216, 285.0, 430.0, 430),
                        pulse(402, 206, 315.0, 270.0, 520),
                    ],
                ),
                "advance-gap-new-position-v1",
                "5419d56212f9a01cee5237078933f93bb8eb7d6d55df3d7af495c16d6d468f33",
                &[[110, 265], [360, 450]][..],
                &[[110, 330], [400, 610]][..],
            ),
            _ => return Err("event is outside the Batch 46 pacing repair scope".to_owned()),
        };
    Ok(PacingRepairSpec {
        event,
        event_structure_id,
        source_audio_sha256,
        source_activity_regions_ms: source_regions,
        target_activity_regions_ms: target_regions,
    })
}

struct StyleFunctionSpec {
    event: EventSpec,
    content_profile_id: &'static str,
    event_structure_id: &'static str,
    planned_activity_regions_ms: &'static [[u32; 2]],
}

fn style_function_spec(style_id: &str, event_id: &str) -> Result<StyleFunctionSpec, String> {
    let spec = match (style_id, event_id) {
        ("soft_round--balanced", "save_complete") => style_function(
            event_id,
            650,
            -12.5,
            SemanticMaterial::TonalGesture,
            Direction::Rising,
            vec![
                pulse(40, 130, 300.0, 350.0, 360),
                pulse(260, 160, 355.0, 440.0, 470),
            ],
            "soft-compress-rounded-settle-v1",
            "write-then-soft-lock-v1",
            &[[35, 190], [255, 450]],
        ),
        ("soft_round--balanced", "undo_applied") => style_function(
            event_id,
            700,
            -13.0,
            SemanticMaterial::PanelMotion,
            Direction::Falling,
            vec![
                pulse(45, 190, 455.0, 320.0, 400),
                pulse(360, 130, 335.0, 290.0, 430),
            ],
            "soft-rewind-cushion-v1",
            "backward-arc-then-rest-v1",
            &[[40, 270], [355, 530]],
        ),
        ("soft_round--balanced", "connection_established") => style_function(
            event_id,
            800,
            -12.0,
            SemanticMaterial::TonalGesture,
            Direction::Rising,
            vec![
                pulse(40, 80, 285.0, 315.0, 330),
                pulse(210, 90, 365.0, 395.0, 350),
                pulse(390, 160, 330.0, 455.0, 470),
            ],
            "soft-endpoints-merge-v1",
            "endpoint-a-b-merge-v1",
            &[[35, 140], [205, 325], [385, 585]],
        ),
        ("soft_round--balanced", "drag_drop_committed") => style_function(
            event_id,
            800,
            -12.0,
            SemanticMaterial::PanelMotion,
            Direction::Steady,
            vec![
                pulse(35, 80, 320.0, 350.0, 340),
                pulse(220, 170, 350.0, 405.0, 360),
                pulse(520, 110, 390.0, 320.0, 490),
            ],
            "soft-lift-glide-place-v1",
            "pickup-glide-cushion-land-v1",
            &[[30, 140], [215, 420], [515, 660]],
        ),
        ("crystal_tech--balanced", "save_complete") => style_function(
            event_id,
            520,
            -12.0,
            SemanticMaterial::TonalGesture,
            Direction::Rising,
            vec![
                pulse(25, 60, 620.0, 700.0, 350),
                pulse(145, 130, 790.0, 980.0, 470),
            ],
            "crystal-data-mark-lock-v1",
            "data-mark-then-glass-lock-v1",
            &[[20, 105], [140, 310]],
        ),
        ("crystal_tech--balanced", "undo_applied") => style_function(
            event_id,
            620,
            -12.5,
            SemanticMaterial::TonalGesture,
            Direction::Falling,
            vec![
                pulse(30, 145, 980.0, 610.0, 410),
                pulse(285, 70, 690.0, 560.0, 430),
            ],
            "crystal-reverse-shimmer-tick-v1",
            "reverse-shimmer-then-precise-rest-v1",
            &[[25, 205], [280, 390]],
        ),
        ("crystal_tech--balanced", "connection_established") => style_function(
            event_id,
            680,
            -11.5,
            SemanticMaterial::TonalGesture,
            Direction::Rising,
            vec![
                pulse(25, 55, 610.0, 700.0, 320),
                pulse(145, 55, 825.0, 910.0, 330),
                pulse(270, 140, 720.0, 1040.0, 470),
            ],
            "crystal-two-points-bridge-v1",
            "precise-a-b-bridge-v1",
            &[[20, 105], [140, 220], [265, 445]],
        ),
        ("crystal_tech--balanced", "drag_drop_committed") => style_function(
            event_id,
            680,
            -11.5,
            SemanticMaterial::TonalGesture,
            Direction::Steady,
            vec![
                pulse(20, 65, 720.0, 790.0, 340),
                pulse(165, 130, 820.0, 1010.0, 360),
                pulse(430, 65, 930.0, 690.0, 500),
            ],
            "crystal-lift-streak-snap-v1",
            "glass-lift-streak-snap-v1",
            &[[15, 105], [160, 325], [425, 520]],
        ),
        ("mechanical_tactile--balanced", "save_complete") => style_function(
            event_id,
            600,
            -11.0,
            SemanticMaterial::TactilePress,
            Direction::Steady,
            vec![
                pulse(20, 70, 245.0, 225.0, 390),
                pulse(150, 100, 205.0, 170.0, 520),
            ],
            "mechanical-button-latch-v1",
            "button-press-then-latch-set-v1",
            &[[15, 110], [145, 280]],
        ),
        ("mechanical_tactile--balanced", "undo_applied") => style_function(
            event_id,
            650,
            -11.5,
            SemanticMaterial::SwitchLatch,
            Direction::Falling,
            vec![
                pulse(25, 55, 310.0, 275.0, 350),
                pulse(145, 55, 275.0, 235.0, 360),
                pulse(275, 85, 230.0, 185.0, 480),
            ],
            "mechanical-ratchet-back-v1",
            "two-ratchets-then-detent-v1",
            &[[20, 100], [140, 220], [270, 390]],
        ),
        ("mechanical_tactile--balanced", "connection_established") => style_function(
            event_id,
            680,
            -10.8,
            SemanticMaterial::SwitchLatch,
            Direction::Steady,
            vec![
                pulse(20, 65, 205.0, 230.0, 350),
                pulse(145, 80, 255.0, 235.0, 390),
                pulse(300, 105, 190.0, 155.0, 530),
            ],
            "mechanical-plug-lock-v1",
            "contact-seat-lock-v1",
            &[[15, 110], [140, 250], [295, 435]],
        ),
        ("mechanical_tactile--balanced", "drag_drop_committed") => style_function(
            event_id,
            760,
            -10.8,
            SemanticMaterial::PanelMotion,
            Direction::Steady,
            vec![
                pulse(25, 75, 250.0, 290.0, 380),
                pulse(175, 210, 275.0, 235.0, 370),
                pulse(500, 110, 205.0, 150.0, 560),
            ],
            "mechanical-pick-slide-dock-v1",
            "pickup-slide-dock-thunk-v1",
            &[[20, 125], [170, 420], [495, 645]],
        ),
        ("warm_analog--balanced", "save_complete") => style_function(
            event_id,
            750,
            -12.0,
            SemanticMaterial::TonalGesture,
            Direction::Rising,
            vec![
                pulse(45, 150, 235.0, 285.0, 390),
                pulse(300, 190, 295.0, 385.0, 480),
            ],
            "analog-write-warm-resolve-v1",
            "warm-write-then-resolve-v1",
            &[[40, 230], [295, 525]],
        ),
        ("warm_analog--balanced", "undo_applied") => style_function(
            event_id,
            780,
            -12.5,
            SemanticMaterial::PanelMotion,
            Direction::Falling,
            vec![
                pulse(50, 210, 410.0, 270.0, 410),
                pulse(390, 150, 285.0, 225.0, 450),
            ],
            "analog-rewind-home-v1",
            "warm-rewind-then-home-v1",
            &[[45, 300], [385, 575]],
        ),
        ("warm_analog--balanced", "connection_established") => style_function(
            event_id,
            850,
            -11.8,
            SemanticMaterial::TonalGesture,
            Direction::Rising,
            vec![
                pulse(55, 120, 225.0, 260.0, 350),
                pulse(275, 120, 310.0, 345.0, 370),
                pulse(500, 170, 275.0, 405.0, 480),
            ],
            "analog-call-answer-bind-v1",
            "warm-call-answer-bind-v1",
            &[[50, 205], [270, 425], [495, 705]],
        ),
        ("warm_analog--balanced", "drag_drop_committed") => style_function(
            event_id,
            900,
            -11.5,
            SemanticMaterial::PanelMotion,
            Direction::Steady,
            vec![
                pulse(45, 110, 265.0, 305.0, 360),
                pulse(240, 220, 305.0, 350.0, 380),
                pulse(590, 130, 325.0, 235.0, 520),
            ],
            "analog-lift-travel-settle-v1",
            "warm-lift-travel-settle-v1",
            &[[40, 185], [235, 500], [585, 755]],
        ),
        _ => {
            return Err(
                "style/event is outside the Batch 48 independent functional matrix".to_owned(),
            );
        }
    };
    Ok(spec)
}

fn style_function(
    event_id: &str,
    target_ms: u32,
    target_peak_dbfs: f64,
    semantic_material: SemanticMaterial,
    direction: Direction,
    pulses: Vec<PulseSpec>,
    content_profile_id: &'static str,
    event_structure_id: &'static str,
    planned_activity_regions_ms: &'static [[u32; 2]],
) -> StyleFunctionSpec {
    StyleFunctionSpec {
        event: EventSpec {
            event_id: format!("batch48-{event_id}-{content_profile_id}"),
            label_zh: event_id.to_owned(),
            semantic_material,
            intensity_class: IntensityClass::Normal,
            target_ms,
            target_peak_dbfs,
            expected_onset_count: pulses.len(),
            direction,
            pulses,
        },
        content_profile_id,
        event_structure_id,
        planned_activity_regions_ms,
    }
}

fn role_event(
    event_id: &str,
    target_ms: u32,
    target_peak_dbfs: f64,
    pulses: Vec<PulseSpec>,
) -> EventSpec {
    EventSpec {
        event_id: event_id.to_owned(),
        label_zh: event_id.to_owned(),
        semantic_material: SemanticMaterial::TonalGesture,
        intensity_class: IntensityClass::Normal,
        target_ms,
        target_peak_dbfs,
        expected_onset_count: pulses.len(),
        direction: Direction::Steady,
        pulses,
    }
}

const fn pulse(
    start_ms: u32,
    duration_ms: u32,
    start_hz: f64,
    end_hz: f64,
    amplitude_milli: u32,
) -> PulseSpec {
    PulseSpec {
        start_ms,
        duration_ms,
        start_hz,
        end_hz,
        amplitude_milli,
    }
}

fn detect_activity_regions_ms(left: &[f64], right: &[f64]) -> Vec<[u32; 2]> {
    let window = SAMPLE_RATE_HZ as usize / 200;
    let rms = left
        .chunks(window)
        .zip(right.chunks(window))
        .map(|(left, right)| {
            let square_sum = left
                .iter()
                .zip(right)
                .map(|(left, right)| {
                    let mono = 0.5 * (left + right);
                    mono * mono
                })
                .sum::<f64>();
            (square_sum / left.len().max(1) as f64).sqrt()
        })
        .collect::<Vec<_>>();
    let threshold = rms.iter().copied().fold(0.0_f64, f64::max) * 0.06;
    let mut raw = Vec::new();
    let mut start = None;
    for (index, active) in rms
        .iter()
        .map(|value| *value >= threshold)
        .chain(std::iter::once(false))
        .enumerate()
    {
        if active && start.is_none() {
            start = Some(index as u32 * 5);
        } else if !active && start.is_some() {
            raw.push([start.take().expect("activity start"), index as u32 * 5]);
        }
    }
    let mut merged: Vec<[u32; 2]> = Vec::new();
    for region in raw.into_iter().filter(|region| region[1] - region[0] >= 10) {
        if let Some(previous) = merged.last_mut()
            && region[0] - previous[1] <= 25
        {
            previous[1] = region[1];
        } else {
            merged.push(region);
        }
    }
    merged
}

fn apply_role_activity_gate(samples: &mut [f64], regions_ms: &[[u32; 2]]) {
    let fade_frames = SAMPLE_RATE_HZ as usize / 250;
    for (index, sample) in samples.iter_mut().enumerate() {
        let containing = regions_ms.iter().find(|region| {
            let start = region[0] as usize * SAMPLE_RATE_HZ as usize / 1_000;
            let end = region[1] as usize * SAMPLE_RATE_HZ as usize / 1_000;
            (start..end).contains(&index)
        });
        let Some(region) = containing else {
            *sample = 0.0;
            continue;
        };
        let start = region[0] as usize * SAMPLE_RATE_HZ as usize / 1_000;
        let end = region[1] as usize * SAMPLE_RATE_HZ as usize / 1_000;
        let attack = ((index - start) as f64 / fade_frames as f64).min(1.0);
        let release = ((end - index) as f64 / fade_frames as f64).min(1.0);
        *sample *= (0.5 * PI * attack).sin().powi(2) * (0.5 * PI * release).sin().powi(2);
    }
}

#[derive(Clone, Copy)]
struct SonicFamilyCandidate {
    id: &'static str,
    archetype: Archetype,
    controls: StyleControls,
    fingerprint_source: &'static str,
    shared_dimension_ids: [&'static str; 5],
}

impl SonicFamilyCandidate {
    const CLEAR_RESONANT: Self = Self {
        id: "coherent-clear-resonant-v1",
        archetype: Archetype::NeutralClear,
        controls: StyleControls {
            brightness_milli: 460,
            transient_hardness_milli: 430,
            attack_ms: 6,
            decay_ms: 120,
            modulation_depth_milli: 25,
            stereo_width_milli: 120,
            tail_ms: 80,
            saturation_milli: 100,
            texture_milli: 90,
        },
        fingerprint_source: "coherent-clear-resonant-v1|neutral-harmonic-sine-v1|rounded-click-v1|fast-clean-v1|compact-crossdelay-v1|short-damped-v1|460|430|6|120|25|120|80|100|90",
        shared_dimension_ids: [
            "neutral-harmonic-sine-v1",
            "rounded-click-v1",
            "fast-clean-v1",
            "compact-crossdelay-v1",
            "short-damped-v1",
        ],
    };
    const SOFT_TACTILE: Self = Self {
        id: "coherent-soft-tactile-v1",
        archetype: Archetype::MechanicalTactile,
        controls: StyleControls {
            brightness_milli: 470,
            transient_hardness_milli: 560,
            attack_ms: 4,
            decay_ms: 125,
            modulation_depth_milli: 120,
            stereo_width_milli: 90,
            tail_ms: 90,
            saturation_milli: 180,
            texture_milli: 330,
        },
        fingerprint_source: "coherent-soft-tactile-v1|tactile-inharmonic-noise-v1|soft-contact-v1|tactile-settle-v1|narrow-dry-v1|material-damped-v1|470|560|4|125|120|90|90|180|330",
        shared_dimension_ids: [
            "tactile-inharmonic-noise-v1",
            "soft-contact-v1",
            "tactile-settle-v1",
            "narrow-dry-v1",
            "material-damped-v1",
        ],
    };

    fn from_id(value: &str) -> Option<Self> {
        Some(match value {
            "coherent-clear-resonant-v1" => Self::CLEAR_RESONANT,
            "coherent-soft-tactile-v1" => Self::SOFT_TACTILE,
            _ => return None,
        })
    }
}

fn sonic_family_candidate_event(event_id: &str) -> Result<EventSpec, String> {
    if event_id == "workflow_step_advanced" {
        return Ok(EventSpec {
            event_id: event_id.to_owned(),
            label_zh: "流程进入下一步".to_owned(),
            semantic_material: SemanticMaterial::ProgressStep,
            intensity_class: IntensityClass::Normal,
            target_ms: 720,
            target_peak_dbfs: -11.0,
            expected_onset_count: 3,
            direction: Direction::Rising,
            pulses: vec![
                PulseSpec {
                    start_ms: 28,
                    duration_ms: 95,
                    start_hz: 260.0,
                    end_hz: 335.0,
                    amplitude_milli: 420,
                },
                PulseSpec {
                    start_ms: 174,
                    duration_ms: 105,
                    start_hz: 330.0,
                    end_hz: 430.0,
                    amplitude_milli: 480,
                },
                PulseSpec {
                    start_ms: 354,
                    duration_ms: 155,
                    start_hz: 425.0,
                    end_hz: 520.0,
                    amplitude_milli: 540,
                },
            ],
        });
    }
    let source_id = if event_id == "progress_increment" {
        "progress_tick"
    } else {
        event_id
    };
    let mut event = event_registry()?
        .events
        .iter()
        .find(|event| event.event_id == source_id)
        .cloned()
        .ok_or_else(|| "event is outside the Batch 44 sonic family scope".to_owned())?;
    event.event_id = event_id.to_owned();
    Ok(event)
}

fn event_structure_id(event_id: &str) -> Result<&'static str, String> {
    Ok(match event_id {
        "toggle_on" => "contact-rise-land-v1",
        "toggle_off" => "contact-fall-land-v1",
        "panel_open" => "contact-expand-land-v1",
        "panel_close" => "contact-contract-stop-v1",
        "hover" => "single-soft-touch-v1",
        "progress_increment" => "small-step-land-v1",
        "workflow_step_advanced" => "advance-gap-new-position-v1",
        "delete_commit" => "onset-dissolve-low-stop-v1",
        "denied" => "attempt-block-low-stop-v1",
        "achievement" => "multi-rise-bloom-finish-v1",
        _ => return Err("event is outside the Batch 44 sonic family scope".to_owned()),
    })
}

fn render_system_interaction_with_styles(
    event_id: &str,
    style_id: &str,
    styles: &StyleRegistry,
) -> Result<SystemInteractionV2RenderedAudio, String> {
    let events = event_registry()?;
    let event = events
        .events
        .iter()
        .find(|value| value.event_id == event_id)
        .ok_or_else(|| "unknown v2 system interaction event".to_owned())?;
    let style = styles
        .profiles
        .iter()
        .find(|value| value.style_id == style_id)
        .ok_or_else(|| "unknown v2 system interaction style".to_owned())?;
    let archetype = Archetype::from_id(&style.archetype_id)
        .ok_or_else(|| "unknown v2 style archetype".to_owned())?;
    let (left, right) = render_samples(event, style.controls, archetype)?;
    let frames = left.len();
    Ok(SystemInteractionV2RenderedAudio {
        event_id: event.event_id.clone(),
        style_id: style.style_id.clone(),
        label_zh: event.label_zh.clone(),
        target_peak_dbfs: event.target_peak_dbfs,
        expected_onset_count: event.expected_onset_count,
        direction: match event.direction {
            Direction::Rising => "rising",
            Direction::Falling => "falling",
            Direction::Steady => "steady",
        }
        .to_owned(),
        style_fingerprint: style.source_profile_fingerprint.clone(),
        wav_bytes: encode_pcm24_stereo_wav(&left, &right),
        frames,
    })
}

#[derive(Clone, Copy)]
enum Archetype {
    NeutralClear,
    SoftRound,
    CrystalTech,
    MechanicalTactile,
    RetroPixel,
    PlayfulBubble,
    DarkCinematic,
    LuxuryGlass,
    WarmAnalog,
    MinimalZen,
    ArcadePunch,
    HolographicAir,
    IndustrialRugged,
    FantasyRune,
    BioOrganic,
    CyberGlitch,
}

impl Archetype {
    fn from_id(value: &str) -> Option<Self> {
        Some(match value {
            "neutral_clear" => Self::NeutralClear,
            "soft_round" => Self::SoftRound,
            "crystal_tech" => Self::CrystalTech,
            "mechanical_tactile" => Self::MechanicalTactile,
            "retro_pixel" => Self::RetroPixel,
            "playful_bubble" => Self::PlayfulBubble,
            "dark_cinematic" => Self::DarkCinematic,
            "luxury_glass" => Self::LuxuryGlass,
            "warm_analog" => Self::WarmAnalog,
            "minimal_zen" => Self::MinimalZen,
            "arcade_punch" => Self::ArcadePunch,
            "holographic_air" => Self::HolographicAir,
            "industrial_rugged" => Self::IndustrialRugged,
            "fantasy_rune" => Self::FantasyRune,
            "bio_organic" => Self::BioOrganic,
            "cyber_glitch" => Self::CyberGlitch,
            _ => return None,
        })
    }
}

fn render_samples(
    event: &EventSpec,
    controls: StyleControls,
    archetype: Archetype,
) -> Result<(Vec<f64>, Vec<f64>), String> {
    let render_rate = f64::from(SAMPLE_RATE_HZ) * OVERSAMPLE as f64;
    let length = (u64::from(event.target_ms) * u64::from(SAMPLE_RATE_HZ) / 1_000) as usize;
    let high_length = length * OVERSAMPLE;
    let mut left = vec![0.0; high_length];
    let mut right = vec![0.0; high_length];
    let attack_s = f64::from(controls.attack_ms) / 1_000.0;
    let decay_s = (f64::from(controls.decay_ms) / 1_000.0 * 0.58).max(0.035);
    let width = f64::from(controls.stereo_width_milli) / 1_000.0;
    let modulation = f64::from(controls.modulation_depth_milli) / 1_000.0;
    let saturation = f64::from(controls.saturation_milli) / 1_000.0;
    let texture = f64::from(controls.texture_milli) / 1_000.0;
    let hardness = f64::from(controls.transient_hardness_milli) / 1_000.0;
    for (pulse_index, pulse) in event.pulses.iter().enumerate() {
        let start = (f64::from(pulse.start_ms) * render_rate / 1_000.0).round() as usize;
        let duration_s = f64::from(pulse.duration_ms) / 1_000.0;
        let render_s = ((high_length - start) as f64 / render_rate)
            .min(duration_s + f64::from(controls.tail_ms) / 1_000.0 + 0.10);
        let render_samples = (render_s * render_rate).round() as usize;
        let mut phase = 0.0;
        for offset in 0..render_samples {
            let time_s = offset as f64 / render_rate;
            let position = (time_s / duration_s).min(1.0);
            let frequency = pulse.start_hz + (pulse.end_hz - pulse.start_hz) * position;
            let motion = style_motion(archetype, time_s, modulation, pulse_index);
            phase += 2.0 * PI * frequency * motion / render_rate;
            let attack = (0.5 * PI * (time_s / attack_s.max(1.0 / render_rate)).min(1.0))
                .sin()
                .powi(2);
            let mut envelope = attack * (-time_s / decay_s).exp();
            if time_s > duration_s {
                envelope *= (-(time_s - duration_s)
                    / (f64::from(controls.tail_ms) / 2_600.0).max(0.020))
                .exp();
            }
            let global_index = start + offset;
            let salt = event_hash(&event.event_id)
                .wrapping_add(archetype as u32 * 97)
                .wrapping_add(pulse_index as u32 * 37);
            let noise = deterministic_noise(global_index, salt);
            let previous_noise = deterministic_noise(global_index.saturating_sub(1), salt);
            let colored_noise = 0.72 * noise + 0.28 * (noise - previous_noise);
            let carrier = source_sample(archetype, phase, time_s, colored_noise, pulse_index);
            let semantic = semantic_material_sample(
                event.semantic_material,
                time_s,
                duration_s,
                phase,
                colored_noise,
                hardness,
                texture,
                pulse_index,
            );
            let style_texture = colored_noise * texture * 0.055 * (-time_s / 0.045).exp();
            let mut value = envelope * (0.68 * carrier + semantic + style_texture);
            value *= f64::from(pulse.amplitude_milli) / 560.0;
            if saturation > 0.0 {
                let drive = 1.0 + 2.1 * saturation;
                value = (value * drive).tanh() / drive.tanh();
            }
            let pan_motion = match archetype {
                Archetype::HolographicAir | Archetype::FantasyRune => {
                    0.30 * (2.0 * PI * (1.7 + pulse_index as f64) * time_s).sin()
                }
                Archetype::CyberGlitch => {
                    0.42 * if (time_s * 24.0) as usize % 2 == 0 {
                        1.0
                    } else {
                        -1.0
                    }
                }
                _ => 0.0,
            };
            let base_pan =
                (if pulse_index % 2 == 0 { -0.22 } else { 0.22 }) * width + pan_motion * width;
            let pan = base_pan.clamp(-0.82, 0.82);
            left[global_index] += value * ((1.0 - pan) * 0.5).sqrt();
            right[global_index] += value * ((1.0 + pan) * 0.5).sqrt();
        }
    }
    apply_brightness_filter(&mut left, controls.brightness_milli, render_rate);
    apply_brightness_filter(&mut right, controls.brightness_milli, render_rate);
    apply_cross_delay(&mut left, &mut right, controls, render_rate);
    let mut down_left = downsample(&left);
    let mut down_right = downsample(&right);
    remove_mean(&mut down_left);
    remove_mean(&mut down_right);
    let peak = down_left
        .iter()
        .chain(&down_right)
        .map(|value| value.abs())
        .fold(0.0_f64, f64::max);
    if !peak.is_finite() || peak <= 0.01 {
        return Err("v2 renderer produced silence or non-finite audio".to_owned());
    }
    let target = 10.0_f64.powf(event.target_peak_dbfs / 20.0);
    let gain = target / peak;
    for value in down_left.iter_mut().chain(&mut down_right) {
        *value *= gain;
    }
    Ok((down_left, down_right))
}

fn event_hash(value: &str) -> u32 {
    value.bytes().fold(2_166_136_261_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(16_777_619)
    })
}

fn deterministic_noise(index: usize, salt: u32) -> f64 {
    let mut value = (index as u32 + 1)
        .wrapping_mul(0x9E37_79B1)
        .wrapping_add(salt.wrapping_mul(0x85EB_CA77));
    value ^= value >> 16;
    value = value.wrapping_mul(0x7FEB_352D);
    value ^= value >> 15;
    f64::from(value & 0xFFFF) / 32_767.5 - 1.0
}

fn semantic_material_sample(
    material: SemanticMaterial,
    time_s: f64,
    duration_s: f64,
    phase: f64,
    noise: f64,
    hardness: f64,
    texture: f64,
    pulse_index: usize,
) -> f64 {
    let click_decay = 0.0035 + (1.0 - hardness) * 0.012;
    let click = noise * (0.12 + 0.34 * hardness) * (-time_s / click_decay).exp();
    match material {
        SemanticMaterial::TonalGesture => {
            click * 0.35 + 0.09 * (2.7 * phase).sin() * (-time_s / 0.075).exp()
        }
        SemanticMaterial::AirEdgeTouch => {
            0.44 * noise * (-time_s / 0.018).exp()
                + 0.17 * (1.8 * phase).sin() * (-time_s / 0.048).exp()
        }
        SemanticMaterial::TactilePress => {
            click
                + 0.36 * (2.0 * PI * 165.0 * time_s).sin() * (-time_s / 0.060).exp()
                + 0.12 * (2.2 * phase).sin() * (-time_s / 0.028).exp()
        }
        SemanticMaterial::SwitchLatch => {
            click * 0.72
                + 0.22
                    * (2.0 * PI * (230.0 + 35.0 * pulse_index as f64) * time_s).sin()
                    * (-time_s / 0.050).exp()
        }
        SemanticMaterial::PanelMotion => {
            let body = (PI * (time_s / duration_s).min(1.0)).sin();
            click * 0.30 + noise * body * (0.07 + 0.12 * texture)
        }
        SemanticMaterial::ProgressStep => {
            let second = if time_s >= 0.012 {
                noise * (-((time_s - 0.012) / 0.0045)).exp()
            } else {
                0.0
            };
            click * 0.65
                + 0.20 * second
                + 0.16 * (2.0 * PI * 310.0 * time_s).sin() * (-time_s / 0.040).exp()
        }
        SemanticMaterial::DestructiveDissolve => {
            let gate = if (time_s * 95.0) as usize % 3 == 1 {
                0.25
            } else {
                1.0
            };
            gate * noise * (0.18 + 0.28 * texture) * (-time_s / 0.16).exp()
                + 0.24
                    * (2.0 * PI * (170.0 - 45.0 * (time_s / duration_s).min(1.0)) * time_s).sin()
                    * (-time_s / 0.11).exp()
        }
        SemanticMaterial::BlockedReturn => {
            click * 0.55 + 0.42 * (2.0 * PI * 125.0 * time_s).sin() * (-time_s / 0.075).exp()
        }
        SemanticMaterial::RewardBloom => {
            click * 0.22
                + 0.15 * (2.0 * phase).sin() * (-time_s / 0.16).exp()
                + 0.10 * (3.01 * phase + 0.4).sin() * (-time_s / 0.22).exp()
        }
    }
}

fn style_motion(archetype: Archetype, time_s: f64, modulation: f64, pulse_index: usize) -> f64 {
    match archetype {
        Archetype::PlayfulBubble => 1.0 + 0.085 * (-time_s / 0.055).exp(),
        Archetype::BioOrganic => 1.0 + 0.018 * modulation * (2.0 * PI * 7.0 * time_s).sin(),
        Archetype::CyberGlitch => {
            1.0 + 0.012
                * modulation
                * if (time_s * 35.0) as usize % 2 == 0 {
                    1.0
                } else {
                    -1.0
                }
        }
        Archetype::HolographicAir => {
            1.0 + 0.008 * modulation * (2.0 * PI * (11.0 + pulse_index as f64) * time_s).sin()
        }
        _ => 1.0 + 0.002 * modulation * (2.0 * PI * 5.0 * time_s).sin(),
    }
}

fn triangle(phase: f64) -> f64 {
    2.0 / PI * phase.sin().asin()
}

fn source_sample(archetype: Archetype, phase: f64, time_s: f64, noise: f64, pulse: usize) -> f64 {
    match archetype {
        Archetype::NeutralClear => {
            phase.sin() + 0.25 * (2.0 * phase + 0.17).sin() + 0.08 * (3.0 * phase + 0.31).sin()
        }
        Archetype::SoftRound => 0.82 * phase.sin() + 0.13 * (0.5 * phase).sin() + 0.04 * noise,
        Archetype::CrystalTech => {
            (phase
                + 1.15
                    * (-time_s / 0.11).exp()
                    * (2.0 * PI * (83.0 + 17.0 * pulse as f64) * time_s).sin())
            .sin()
                + 0.18 * (2.0 * phase + 0.4).sin()
        }
        Archetype::MechanicalTactile => {
            0.56 * phase.sin() + 0.27 * (1.414 * phase + 0.4).sin() + 0.12 * noise
        }
        Archetype::RetroPixel => {
            ((0.76 * phase.sin().signum() + 0.18 * triangle(2.0 * phase)) * 7.0).round() / 7.0
        }
        Archetype::PlayfulBubble => {
            0.80 * (phase + 0.42 * (2.0 * PI * 13.0 * time_s).sin()).sin()
                + 0.15 * (2.0 * phase).sin()
        }
        Archetype::DarkCinematic => 0.54 * phase.sin() + 0.33 * (0.5 * phase).sin() + 0.08 * noise,
        Archetype::LuxuryGlass => {
            0.58 * phase.sin() + 0.27 * (2.71 * phase + 0.2).sin() + 0.13 * (4.07 * phase).sin()
        }
        Archetype::WarmAnalog => {
            0.55 * triangle(phase)
                + 0.23 * triangle(0.995 * phase + 0.8)
                + 0.14 * (2.0 * phase).sin()
        }
        Archetype::MinimalZen => 0.94 * phase.sin(),
        Archetype::ArcadePunch => {
            0.43 * phase.sin().signum()
                + 0.29 * triangle(1.5 * phase + 0.2)
                + 0.18 * (3.93 * phase + 0.4).sin()
        }
        Archetype::HolographicAir => {
            0.54 * (phase + 1.8 * (2.0 * PI * 31.0 * time_s).sin()).sin()
                + 0.19 * (2.0 * phase).sin()
                + 0.16 * noise
        }
        Archetype::IndustrialRugged => {
            0.40 * phase.sin()
                + 0.30 * (1.73 * phase).sin()
                + 0.20 * (2.37 * phase + 0.6).sin()
                + 0.22 * noise
        }
        Archetype::FantasyRune => {
            (0.78 + 0.22 * (2.0 * PI * 6.5 * time_s).sin())
                * (0.55 * phase.sin()
                    + 0.24 * (2.0 * phase).sin()
                    + 0.15 * (3.01 * phase + 0.5).sin())
        }
        Archetype::BioOrganic => {
            0.64 * phase.sin() * (1.0 + 0.22 * (2.0 * PI * 9.0 * time_s + 0.7 * pulse as f64).sin())
                + 0.18 * (2.43 * phase).sin()
                + 0.12 * noise
        }
        Archetype::CyberGlitch => {
            let gate = if ((time_s * 92.0) as usize + pulse) % 5 == 1 {
                0.12
            } else {
                1.0
            };
            gate * (0.72 * ((phase + 0.8 * (2.0 * PI * 47.0 * time_s).sin()).sin() * 6.0).round()
                / 6.0
                + 0.20 * noise)
        }
    }
}

fn apply_brightness_filter(values: &mut [f64], brightness_milli: u32, sample_rate: f64) {
    let cutoff = 1_500.0 + 14_000.0 * f64::from(brightness_milli) / 1_000.0;
    let alpha = 1.0 - (-2.0 * PI * cutoff / sample_rate).exp();
    let mut state = 0.0;
    for value in values {
        state += alpha * (*value - state);
        *value = state;
    }
}

fn apply_cross_delay(
    left: &mut [f64],
    right: &mut [f64],
    controls: StyleControls,
    sample_rate: f64,
) {
    let width = f64::from(controls.stereo_width_milli) / 1_000.0;
    let delay = ((15.0 + 34.0 * width) * sample_rate / 1_000.0).round() as usize;
    let gain = (f64::from(controls.tail_ms) / 1_900.0).min(0.26) * (0.4 + 0.6 * width);
    if delay == 0 || delay >= left.len() || gain <= 0.01 {
        return;
    }
    let dry_left = left.to_vec();
    let dry_right = right.to_vec();
    for index in delay..left.len() {
        left[index] += dry_right[index - delay] * gain;
        right[index] += dry_left[index - delay] * gain * 0.91;
    }
}

fn downsample(values: &[f64]) -> Vec<f64> {
    values
        .chunks_exact(OVERSAMPLE)
        .map(|chunk| chunk.iter().sum::<f64>() / OVERSAMPLE as f64)
        .collect()
}

fn remove_mean(values: &mut [f64]) {
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    for value in values {
        *value -= mean;
    }
}

fn encode_pcm24_stereo_wav(left: &[f64], right: &[f64]) -> Vec<u8> {
    let data_size = (left.len() * 6) as u32;
    let mut output = Vec::with_capacity(44 + data_size as usize);
    output.extend_from_slice(b"RIFF");
    output.extend_from_slice(&(36 + data_size).to_le_bytes());
    output.extend_from_slice(b"WAVEfmt ");
    output.extend_from_slice(&16_u32.to_le_bytes());
    output.extend_from_slice(&1_u16.to_le_bytes());
    output.extend_from_slice(&2_u16.to_le_bytes());
    output.extend_from_slice(&SAMPLE_RATE_HZ.to_le_bytes());
    output.extend_from_slice(&(SAMPLE_RATE_HZ * 6).to_le_bytes());
    output.extend_from_slice(&6_u16.to_le_bytes());
    output.extend_from_slice(&24_u16.to_le_bytes());
    output.extend_from_slice(b"data");
    output.extend_from_slice(&data_size.to_le_bytes());
    for (&left_value, &right_value) in left.iter().zip(right) {
        for value in [left_value, right_value] {
            let integer = (value * 8_388_607.0)
                .round()
                .clamp(-8_388_608.0, 8_388_607.0) as i32;
            output.extend_from_slice(&integer.to_le_bytes()[..3]);
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v2_registries_are_strict_and_unqualified() {
        validate_system_interaction_v2_registries().expect("registries");
        validate_system_interaction_palette_candidate_registry().expect("candidate registry");
        assert_eq!(system_interaction_v2_event_ids().expect("events").len(), 14);
        assert_eq!(system_interaction_v2_style_ids().expect("styles").len(), 16);
        assert_eq!(
            system_interaction_palette_candidate_style_ids()
                .expect("candidate styles")
                .len(),
            128
        );

        let mut changed: serde_json::Value = serde_json::from_str(STYLE_JSON).expect("json");
        changed["profiles"][0]["controls"]["future"] = serde_json::json!(1);
        assert!(
            parse_style_registry(
                &changed.to_string(),
                "system-interaction-style-runtime-v2",
                16
            )
            .is_err()
        );
        let mut changed: serde_json::Value = serde_json::from_str(EVENT_JSON).expect("json");
        changed["events"][0]["future"] = serde_json::json!(1);
        assert!(parse_event_registry(&changed.to_string()).is_err());
    }

    #[test]
    fn v2_renderer_is_byte_stable_and_event_loudness_is_not_flattened() {
        let first =
            render_system_interaction_v2("hover", "neutral_clear--balanced").expect("hover");
        let second =
            render_system_interaction_v2("hover", "neutral_clear--balanced").expect("hover");
        let select =
            render_system_interaction_v2("select", "neutral_clear--balanced").expect("select");
        assert_eq!(first.wav_bytes, second.wav_bytes);
        assert_ne!(first.wav_bytes, select.wav_bytes);
        assert_eq!(&first.wav_bytes[..4], b"RIFF");
        assert_eq!(first.target_peak_dbfs, -13.0);
        assert_eq!(select.target_peak_dbfs, -9.0);
    }

    #[test]
    fn palette_candidate_renderer_is_isolated_and_byte_stable() {
        let first =
            render_system_interaction_palette_candidate("confirm", "crystal_tech--spacious")
                .expect("candidate");
        let second =
            render_system_interaction_palette_candidate("confirm", "crystal_tech--spacious")
                .expect("candidate");
        let balanced = render_system_interaction_v2("confirm", "crystal_tech--balanced")
            .expect("production runtime baseline");
        assert_eq!(first.wav_bytes, second.wav_bytes);
        assert_ne!(first.wav_bytes, balanced.wav_bytes);
        assert!(render_system_interaction_v2("confirm", "crystal_tech--spacious").is_err());
    }

    #[test]
    fn batch44_sonic_family_candidates_are_complete_distinct_and_isolated() {
        use std::hash::{DefaultHasher, Hash, Hasher};

        let events = [
            "toggle_on",
            "toggle_off",
            "panel_open",
            "panel_close",
            "hover",
            "progress_increment",
            "workflow_step_advanced",
            "delete_commit",
            "denied",
            "achievement",
        ];
        let families = ["coherent-clear-resonant-v1", "coherent-soft-tactile-v1"];
        let mut audio_hashes = HashSet::new();
        let mut family_dimensions = Vec::new();
        for family_id in families {
            let mut fingerprint = None;
            let mut dimensions = None;
            for event_id in events {
                let first = render_system_interaction_sonic_family_candidate(event_id, family_id)
                    .expect("Batch 44 candidate");
                let second = render_system_interaction_sonic_family_candidate(event_id, family_id)
                    .expect("byte-stable Batch 44 candidate");
                assert_eq!(first.wav_bytes, second.wav_bytes);
                assert_eq!(&first.wav_bytes[..4], b"RIFF");
                assert!(!first.event_structure_id.is_empty());
                assert_eq!(first.shared_dimension_ids.len(), 5);
                assert_eq!(
                    fingerprint.get_or_insert(first.family_fingerprint_sha256.clone()),
                    &first.family_fingerprint_sha256
                );
                assert_eq!(
                    dimensions.get_or_insert(first.shared_dimension_ids.clone()),
                    &first.shared_dimension_ids
                );
                let mut hasher = DefaultHasher::new();
                first.wav_bytes.hash(&mut hasher);
                assert!(
                    audio_hashes.insert(hasher.finish()),
                    "duplicate Batch 44 audio {family_id}/{event_id}"
                );
            }
            family_dimensions.push(dimensions.expect("family dimensions"));
        }
        assert_eq!(audio_hashes.len(), 20);
        assert!(
            family_dimensions[0]
                .iter()
                .zip(&family_dimensions[1])
                .all(|(left, right)| left != right)
        );
        assert!(render_system_interaction_sonic_family_candidate("confirm", families[0]).is_err());
        assert!(render_system_interaction_sonic_family_candidate(events[0], "future").is_err());
    }

    #[test]
    fn batch45_role_repairs_bind_real_production_timelines_and_the_a_family() {
        let events = [
            "toggle_on",
            "toggle_off",
            "hover",
            "progress_increment",
            "workflow_step_advanced",
        ];
        let a_reference = render_system_interaction_sonic_family_candidate(
            "panel_open",
            "coherent-clear-resonant-v1",
        )
        .expect("accepted A-family reference");
        let mut hashes = HashSet::new();
        let expected_frames = [20_160, 20_160, 8_640, 17_280, 34_560];
        for (event_id, expected_frames) in events.into_iter().zip(expected_frames) {
            let first = render_system_interaction_role_repair_candidate(event_id)
                .expect("Batch 45 role repair");
            let second = render_system_interaction_role_repair_candidate(event_id)
                .expect("byte-stable Batch 45 role repair");
            assert_eq!(first.wav_bytes, second.wav_bytes);
            assert_eq!(first.family_id, "coherent-clear-resonant-v1");
            assert_eq!(
                first.family_fingerprint_sha256,
                a_reference.family_fingerprint_sha256
            );
            assert_eq!(first.shared_dimension_ids, a_reference.shared_dimension_ids);
            assert_eq!(
                first.production_activity_regions_ms,
                first.candidate_activity_regions_ms
            );
            assert_eq!(first.frames, expected_frames);
            use std::hash::{DefaultHasher, Hash, Hasher};
            let mut hasher = DefaultHasher::new();
            first.wav_bytes.hash(&mut hasher);
            assert!(hashes.insert(hasher.finish()));
        }
        assert_eq!(hashes.len(), 5);
        assert!(render_system_interaction_role_repair_candidate("panel_open").is_err());
    }

    #[test]
    fn batch46_pacing_repairs_preserve_topology_and_raise_active_ratio() {
        let expected = [
            ("toggle_on", 20_160, 559, 2),
            ("toggle_off", 20_160, 559, 2),
            ("hover", 8_640, 555, 1),
            ("progress_increment", 17_280, 583, 2),
            ("workflow_step_advanced", 34_560, 597, 2),
        ];
        let mut hashes = HashSet::new();
        for (event_id, frames, active_ratio_permille, onset_count) in expected {
            let first = render_system_interaction_pacing_repair_candidate(event_id)
                .expect("Batch 46 pacing repair");
            let second = render_system_interaction_pacing_repair_candidate(event_id)
                .expect("byte-stable Batch 46 pacing repair");
            assert_eq!(first.wav_bytes, second.wav_bytes);
            assert_eq!(first.frames, frames);
            assert_eq!(first.source_family_id, "coherent-clear-resonant-v1");
            assert_eq!(first.pacing_profile_id, "perceptible-standard-v1");
            assert_eq!(first.active_ratio_permille, active_ratio_permille);
            assert_eq!(first.target_activity_regions_ms.len(), onset_count);
            assert_eq!(first.candidate_activity_regions_ms.len(), onset_count);
            assert!(
                first
                    .target_activity_regions_ms
                    .iter()
                    .zip(&first.candidate_activity_regions_ms)
                    .all(|(target, actual)| target[0].abs_diff(actual[0]) <= 15
                        && target[1].abs_diff(actual[1]) <= 30)
            );
            assert!(
                first
                    .target_activity_regions_ms
                    .iter()
                    .map(|region| region[1] - region[0])
                    .sum::<u32>()
                    > first
                        .source_activity_regions_ms
                        .iter()
                        .map(|region| region[1] - region[0])
                        .sum::<u32>()
            );
            use std::hash::{DefaultHasher, Hash, Hasher};
            let mut hasher = DefaultHasher::new();
            first.wav_bytes.hash(&mut hasher);
            assert!(hashes.insert(hasher.finish()));
        }
        assert_eq!(hashes.len(), 5);
        assert!(render_system_interaction_pacing_repair_candidate("panel_open").is_err());
    }

    #[test]
    fn batch47_role_class_pacing_authority_is_exact_and_fail_closed() {
        let toggle = system_interaction_pacing_authority("toggle_on").expect("toggle authority");
        let toggle_off =
            system_interaction_pacing_authority("toggle_off").expect("toggle mirror authority");
        let hover = system_interaction_pacing_authority("hover").expect("hover authority");
        let progress = system_interaction_pacing_authority("progress_increment")
            .expect("blocked progress authority");
        let workflow = system_interaction_pacing_authority("workflow_step_advanced")
            .expect("bounded workflow authority");
        assert!(toggle.production_pacing_allowed);
        assert!(toggle_off.production_pacing_allowed);
        assert!(hover.production_pacing_allowed);
        assert_eq!(toggle.active_ratio_permille, Some(559));
        assert_eq!(
            toggle.target_activity_regions_ms,
            toggle_off.target_activity_regions_ms
        );
        assert_eq!(hover.active_ratio_permille, Some(555));
        assert!(!progress.production_pacing_allowed);
        assert_eq!(
            (progress.lower_bound_permille, progress.upper_bound_permille),
            (Some(305), Some(583))
        );
        assert!(!workflow.production_pacing_allowed);
        assert_eq!(
            (workflow.lower_bound_permille, workflow.upper_bound_permille),
            (Some(340), Some(597))
        );
        assert!(progress.candidate_audio_sha256.is_none());
        assert!(workflow.candidate_audio_sha256.is_none());
        assert!(system_interaction_pacing_authority("panel_open").is_err());

        let mut mutation: serde_json::Value =
            serde_json::from_str(PACING_AUTHORITY_JSON).expect("canonical pacing authority JSON");
        mutation["global_active_ratio_rule_granted"] = serde_json::json!(true);
        assert!(parse_pacing_authority(&mutation.to_string()).is_err());
        let mut mutation: serde_json::Value =
            serde_json::from_str(PACING_AUTHORITY_JSON).expect("canonical pacing authority JSON");
        mutation["roles"][2]["production_pacing_allowed"] = serde_json::json!(true);
        assert!(parse_pacing_authority(&mutation.to_string()).is_err());
        let mut mutation: serde_json::Value =
            serde_json::from_str(PACING_AUTHORITY_JSON).expect("canonical pacing authority JSON");
        mutation["roles"][3]["upper_bound_permille"] = serde_json::json!(500);
        assert!(parse_pacing_authority(&mutation.to_string()).is_err());
    }

    #[test]
    fn batch48_styles_use_independent_function_content_without_duplicate_audio() {
        let styles = [
            "soft_round--balanced",
            "crystal_tech--balanced",
            "mechanical_tactile--balanced",
            "warm_analog--balanced",
        ];
        let events = [
            "save_complete",
            "undo_applied",
            "connection_established",
            "drag_drop_committed",
        ];
        let mut audio_hashes = HashSet::new();
        for event_id in events {
            let mut content_profiles = HashSet::new();
            let mut structure_ids = HashSet::new();
            let mut planned_timelines = HashSet::new();
            for style_id in styles {
                let first = render_system_interaction_style_function_candidate(style_id, event_id)
                    .expect("Batch 48 style-function candidate");
                let second = render_system_interaction_style_function_candidate(style_id, event_id)
                    .expect("byte-stable Batch 48 style-function candidate");
                assert_eq!(first.wav_bytes, second.wav_bytes);
                assert_eq!(first.style_id, style_id);
                assert_eq!(first.event_id, event_id);
                assert_eq!(
                    first.expected_onset_count,
                    first.candidate_activity_regions_ms.len()
                );
                assert!(first.target_peak_dbfs <= -10.0);
                assert!(content_profiles.insert(first.content_profile_id));
                assert!(structure_ids.insert(first.event_structure_id));
                assert!(planned_timelines.insert(first.planned_activity_regions_ms));
                use std::hash::{DefaultHasher, Hash, Hasher};
                let mut hasher = DefaultHasher::new();
                first.wav_bytes.hash(&mut hasher);
                assert!(audio_hashes.insert(hasher.finish()));
            }
            assert_eq!(content_profiles.len(), 4);
            assert_eq!(structure_ids.len(), 4);
            assert_eq!(planned_timelines.len(), 4);
        }
        assert_eq!(audio_hashes.len(), 16);
        assert!(
            render_system_interaction_style_function_candidate(
                "cyber_glitch--balanced",
                "save_complete"
            )
            .is_err()
        );
        assert!(
            render_system_interaction_style_function_candidate("soft_round--balanced", "future")
                .is_err()
        );
    }

    #[test]
    fn v2_all_event_style_pairs_render_without_duplicate_wav() {
        use std::hash::{DefaultHasher, Hash, Hasher};

        let events = system_interaction_v2_event_ids().expect("events");
        let styles = system_interaction_v2_style_ids().expect("styles");
        let mut hashes = HashSet::new();
        for event in &events {
            for style in &styles {
                let rendered = render_system_interaction_v2(event, style).expect("render");
                let mut hasher = DefaultHasher::new();
                rendered.wav_bytes.hash(&mut hasher);
                assert!(hashes.insert(hasher.finish()), "duplicate {event} {style}");
            }
        }
        assert_eq!(hashes.len(), 224);
    }
}
