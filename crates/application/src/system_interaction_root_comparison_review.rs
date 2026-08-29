use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::{
    SystemInteractionCandidatePipelineError, SystemInteractionRootAnchorHumanReviewV1,
    SystemInteractionRootAnchorReviewPackManifestV1, SystemInteractionRootAnchorReviewPackV1,
};

pub const SYSTEM_INTERACTION_ROOT_COMPARISON_REVIEW_PACK_CONTRACT: &str =
    "timbre_system_interaction_root_comparison_review_pack_v1";
pub const SYSTEM_INTERACTION_ROOT_COMPARISON_HUMAN_REVIEW_CONTRACT: &str =
    "timbre_system_interaction_root_comparison_human_review_v1";

const EXPECTED_THEMES: [&str; 3] = ["polymer_dimple", "porcelain_point", "raster_logic"];
const EXPECTED_BINDING_IDS: [&str; 3] = [
    "polymer_dimple_menu_item_selected_root_to_select_v1",
    "porcelain_point_menu_item_selected_root_to_select_v1",
    "raster_logic_menu_item_selected_root_to_select_v1",
];
const EXPECTED_STYLE_IDS: [&str; 3] = [
    "soft_round--balanced",
    "luxury_glass--balanced",
    "retro_pixel--balanced",
];
const EXPECTED_REVIEW_ITEMS: [&str; 3] = ["style_a", "style_b", "style_c"];
const EXPECTED_AUDIO_FILES: [&str; 3] = [
    "01-polymer-dimple.wav",
    "02-porcelain-point.wav",
    "03-raster-logic.wav",
];
const EXPECTED_DISPLAY_NAMES: [&str; 3] = ["柔毡陷扣", "瓷点轻触", "栅格逻辑"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionRootComparisonReviewItemV1 {
    pub review_item_id: String,
    pub order: u8,
    pub display_name: String,
    pub mechanism_summary: String,
    pub causal_summary: String,
    pub forbidden_interpretations: Vec<String>,
    pub audio_file: String,
    pub root_pack_manifest_sha256: String,
    pub root_pack: SystemInteractionRootAnchorReviewPackManifestV1,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionRootComparisonReviewPackManifestV1 {
    pub contract: String,
    pub package_id: String,
    pub package_sha256: String,
    pub event_id: String,
    pub catalog_slot_id: String,
    pub production_reachable: bool,
    pub items: Vec<SystemInteractionRootComparisonReviewItemV1>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RootComparisonPackContent<'a> {
    contract: &'a str,
    event_id: &'a str,
    catalog_slot_id: &'a str,
    production_reachable: bool,
    items: &'a [SystemInteractionRootComparisonReviewItemV1],
}

pub struct SystemInteractionRootComparisonReviewPackV1 {
    manifest: SystemInteractionRootComparisonReviewPackManifestV1,
    root_packs: [SystemInteractionRootAnchorReviewPackV1; 3],
}

impl SystemInteractionRootComparisonReviewPackV1 {
    /// Builds a three-style comparison envelope from exact machine-approved root packs.
    ///
    /// The envelope has no audio authority of its own: every item must already have passed the
    /// Rust root pipeline and the existing one-item root-pack constructor.
    ///
    /// # Errors
    /// Returns an error for order, theme, event, target, source, score, WAV, or package drift.
    pub fn build(
        root_packs: [SystemInteractionRootAnchorReviewPackV1; 3],
    ) -> Result<Self, SystemInteractionCandidatePipelineError> {
        let mut package_ids = HashSet::new();
        let mut binding_ids = HashSet::new();
        let mut score_sha256s = HashSet::new();
        let mut wav_sha256s = HashSet::new();
        let mut engine_source_sha256s = HashSet::new();
        let mut items = Vec::with_capacity(3);

        for (index, pack) in root_packs.iter().enumerate() {
            let manifest = pack.manifest();
            let receipt = pack.receipt();
            if manifest.root_target.theme_id != EXPECTED_THEMES[index]
                || manifest.root_target.binding_id != EXPECTED_BINDING_IDS[index]
                || manifest.root_target.style_id != EXPECTED_STYLE_IDS[index]
                || manifest.root_target.event_id != "menu_item_selected"
                || manifest.root_target.slot_id != "select"
                || manifest.item.event_id != "menu_item_selected"
                || manifest.item.slot_id != "candidate_01"
                || manifest.production_reachable
                || !receipt.passed
                || !receipt.review_pack_allowed
                || !receipt.causal_phase_legibility_passed
                || !receipt.causal_radiation_passed
                || receipt.theme_id != manifest.root_target.theme_id
                || receipt.event_id != manifest.root_target.event_id
                || receipt.score_sha256 != manifest.item.score_sha256
                || receipt.wav_sha256.as_deref() != Some(manifest.item.wav_sha256.as_str())
            {
                return Err(error(
                    "root comparison item is not an exact approved root pack",
                ));
            }
            let engine_source_sha256 = receipt
                .engine_source_sha256
                .as_deref()
                .ok_or_else(|| error("root comparison item has no engine identity"))?;
            if !package_ids.insert(manifest.package_id.as_str())
                || !binding_ids.insert(manifest.root_target.binding_id.as_str())
                || !score_sha256s.insert(manifest.item.score_sha256.as_str())
                || !wav_sha256s.insert(manifest.item.wav_sha256.as_str())
                || !engine_source_sha256s.insert(engine_source_sha256)
            {
                return Err(error(
                    "root comparison items are not implementation-independent",
                ));
            }
            let root_pack_manifest_bytes = serde_json::to_vec_pretty(manifest)
                .map_err(|source| error(format!("serialize root pack manifest: {source}")))?;
            let root_pack_manifest_sha256 =
                crate::music_arrangement::sha256_hex(&root_pack_manifest_bytes);
            let (mechanism_summary, causal_summary, forbidden_interpretations) =
                registered_copy(index);
            items.push(SystemInteractionRootComparisonReviewItemV1 {
                review_item_id: EXPECTED_REVIEW_ITEMS[index].to_owned(),
                order: u8::try_from(index + 1).expect("three-item order"),
                display_name: EXPECTED_DISPLAY_NAMES[index].to_owned(),
                mechanism_summary: mechanism_summary.to_owned(),
                causal_summary: causal_summary.to_owned(),
                forbidden_interpretations: forbidden_interpretations
                    .iter()
                    .map(|value| (*value).to_owned())
                    .collect(),
                audio_file: EXPECTED_AUDIO_FILES[index].to_owned(),
                root_pack_manifest_sha256,
                root_pack: manifest.clone(),
            });
        }

        let content = RootComparisonPackContent {
            contract: SYSTEM_INTERACTION_ROOT_COMPARISON_REVIEW_PACK_CONTRACT,
            event_id: "menu_item_selected",
            catalog_slot_id: "select",
            production_reachable: false,
            items: &items,
        };
        let package_sha256 = crate::canonical_sha256(&content)
            .map_err(|source| error(format!("hash root comparison pack: {source}")))?;
        Ok(Self {
            manifest: SystemInteractionRootComparisonReviewPackManifestV1 {
                contract: SYSTEM_INTERACTION_ROOT_COMPARISON_REVIEW_PACK_CONTRACT.to_owned(),
                package_id: format!("system_root_comparison_{}", &package_sha256[..16]),
                package_sha256,
                event_id: "menu_item_selected".to_owned(),
                catalog_slot_id: "select".to_owned(),
                production_reachable: false,
                items,
            },
            root_packs,
        })
    }

    #[must_use]
    pub const fn manifest(&self) -> &SystemInteractionRootComparisonReviewPackManifestV1 {
        &self.manifest
    }

    #[must_use]
    pub const fn root_packs(&self) -> &[SystemInteractionRootAnchorReviewPackV1; 3] {
        &self.root_packs
    }

    pub fn read_audio(
        &self,
        package_sha256: &str,
        review_item_id: &str,
    ) -> Result<&[u8], SystemInteractionCandidatePipelineError> {
        if package_sha256 != self.manifest.package_sha256 {
            return Err(error("root comparison audio request is stale or unbound"));
        }
        let index = EXPECTED_REVIEW_ITEMS
            .iter()
            .position(|value| *value == review_item_id)
            .ok_or_else(|| error("root comparison review item is unknown"))?;
        let pack = &self.root_packs[index];
        pack.read_audio(
            &pack.manifest().package_sha256,
            &pack.manifest().item.slot_id,
        )
    }

    pub fn validate_human_review(
        &self,
        submission: &SystemInteractionRootComparisonHumanReviewV1,
    ) -> Result<(), SystemInteractionCandidatePipelineError> {
        submission.validate()?;
        if submission.package_id != self.manifest.package_id
            || submission.package_sha256 != self.manifest.package_sha256
            || submission.reviews.len() != self.root_packs.len()
        {
            return Err(error(
                "root comparison human review package binding drifted",
            ));
        }
        let mut nested_review_ids = HashSet::new();
        for (index, review) in submission.reviews.iter().enumerate() {
            if review.review_item_id != EXPECTED_REVIEW_ITEMS[index]
                || review.root_review.reviewer_id != submission.reviewer_id
                || review.root_review.reviewed_at_utc != submission.reviewed_at_utc
                || !nested_review_ids.insert(review.root_review.review_id.as_str())
            {
                return Err(error("root comparison human review order drifted"));
            }
            self.root_packs[index].validate_human_review(&review.root_review)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionRootComparisonHumanReviewV1 {
    pub contract: String,
    pub review_id: String,
    pub reviewer_id: String,
    pub reviewed_at_utc: String,
    pub package_id: String,
    pub package_sha256: String,
    pub reviews: Vec<SystemInteractionRootComparisonHumanReviewItemV1>,
    pub same_family_pairs: Vec<SystemInteractionRootComparisonPairReviewV1>,
    pub human_review_complete: bool,
    pub production_qualification_granted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionRootComparisonHumanReviewItemV1 {
    pub review_item_id: String,
    pub root_review: SystemInteractionRootAnchorHumanReviewV1,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemInteractionRootComparisonPairRelationship {
    Independent,
    SameFamilyMinorVariant,
    Uncertain,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionRootComparisonPairReviewV1 {
    #[serde(rename = "left")]
    pub left_review_item_id: String,
    #[serde(rename = "right")]
    pub right_review_item_id: String,
    pub relationship: SystemInteractionRootComparisonPairRelationship,
    pub notes: String,
}

impl SystemInteractionRootComparisonHumanReviewV1 {
    fn validate(&self) -> Result<(), SystemInteractionCandidatePipelineError> {
        if self.contract != SYSTEM_INTERACTION_ROOT_COMPARISON_HUMAN_REVIEW_CONTRACT
            || !valid_token(&self.review_id)
            || self.reviewer_id != "human_reviewer"
            || !valid_utc_timestamp(&self.reviewed_at_utc)
            || !valid_token(&self.package_id)
            || !valid_sha256(&self.package_sha256)
            || self.reviews.len() != 3
            || self.same_family_pairs.len() != 3
            || !self.human_review_complete
            || self.production_qualification_granted
        {
            return Err(error("root comparison human review contract is invalid"));
        }
        let expected_pairs = [
            ("style_a", "style_b"),
            ("style_a", "style_c"),
            ("style_b", "style_c"),
        ];
        for (pair, (left, right)) in self.same_family_pairs.iter().zip(expected_pairs) {
            if pair.left_review_item_id != left
                || pair.right_review_item_id != right
                || pair.notes.chars().count() > 1_000
                || pair.notes.chars().any(char::is_control)
            {
                return Err(error("root comparison pair review is invalid or reordered"));
            }
        }
        Ok(())
    }
}

fn registered_copy(index: usize) -> (&'static str, &'static str, &'static [&'static str]) {
    match index {
        0 => (
            "非线性聚合物薄膜越过微型势垒并阻尼落稳；没有自由振荡器或额外闭合声。",
            "选中膜发生一次连续陷扣并自行稳定。",
            &["按钮执行", "气泡", "吸盘", "低频闷鼓", "第二次确认"],
        ),
        1 => (
            "一次带限点接触把能量连续传入高阻尼瓷片非整数模态。",
            "接触标记立即转入同一瓷片的短促衰减，没有第二次再激励。",
            &["铃铛", "消息通知", "玻璃杯", "硬币", "长高频振铃"],
        ),
        2 => (
            "单次 Gray-code 地址边沿驱动开关电容网络，已有电荷随后被锁存并快速耗散。",
            "地址写入连续转入同一电路状态的锁存耗散。",
            &["普通电子哔声", "激光", "游戏硬币", "射击", "数据 chatter"],
        ),
        _ => unreachable!("three registered comparison items"),
    }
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

fn valid_utc_timestamp(value: &str) -> bool {
    let bytes = value.as_bytes();
    (bytes.len() == 20 || (22..=30).contains(&bytes.len()))
        && bytes.last() == Some(&b'Z')
        && bytes.get(4) == Some(&b'-')
        && bytes.get(7) == Some(&b'-')
        && bytes.get(10) == Some(&b'T')
        && bytes.get(13) == Some(&b':')
        && bytes.get(16) == Some(&b':')
        && [0..4, 5..7, 8..10, 11..13, 14..16, 17..19]
            .into_iter()
            .all(|range| bytes[range].iter().all(u8::is_ascii_digit))
        && (bytes.len() == 20
            || (bytes.get(19) == Some(&b'.')
                && bytes[20..bytes.len() - 1].iter().all(u8::is_ascii_digit)))
}

fn error(message: impl Into<String>) -> SystemInteractionCandidatePipelineError {
    SystemInteractionCandidatePipelineError::new(message)
}
