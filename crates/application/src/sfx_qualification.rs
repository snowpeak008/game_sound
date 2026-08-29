use std::{collections::HashSet, fmt};

use serde::{Deserialize, Serialize};

use crate::{SfxCategory, SfxProductionIntentV1, SfxPromptStrategy, canonical_sha256};

pub const SFX_STAGE_A_SCHEMA_VERSION: &str = "1.0.0";
pub const SFX_STAGE_A_EXPECTED_TRIAL_COUNT: usize = 48;
pub const SFX_STAGE_A_SEED_COUNT: usize = 3;
pub const SFX_STAGE_A_STRATEGY_COUNT: usize = 2;
pub const SFX_STAGE_A_SUITE_SHA256: &str =
    "ab70800fd7dbaffc57599f80e742c0d8fe6ce6d2f12001ded2cbb16babbdd321";
pub const SFX_STAGE_A_PLAN_SHA256: &str =
    "8bf337debed8548dff8915755713274cea8193c2ac3c95c291b4b51c80024efb";

const EMBEDDED_STAGE_A_SUITE: &str =
    include_str!("../../../schemas/sfx/qualification/stage-a-core-suite.v1.json");
const FROZEN_STAGE_A_SEEDS: [u32; SFX_STAGE_A_SEED_COUNT] = [104_729, 130_363, 155_921];
const STAGE_A_PLAN_ID: &str = "sfx-stage-a-core-plan-v1";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SfxStageASuiteV1 {
    pub schema_version: String,
    pub suite_id: String,
    pub phase: String,
    pub categories: Vec<SfxStageACategorySuiteV1>,
    pub prompt_strategies: Vec<SfxPromptStrategy>,
    pub frozen_seed_set_id: String,
    pub seed_count: usize,
    pub expected_trial_count: usize,
    pub allow_seed_extension: bool,
    pub qualification_granted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SfxStageACategorySuiteV1 {
    pub category: SfxCategory,
    pub scenarios: Vec<SfxStageAScenarioV1>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SfxStageAScenarioV1 {
    pub scenario_id: String,
    pub intent: SfxProductionIntentV1,
}

/// Internal execution plan. Seeds are deliberately confined to this non-wire type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SfxStageAPlanV1 {
    pub schema_version: String,
    pub plan_id: String,
    pub suite_id: String,
    pub suite_sha256: String,
    pub frozen_seed_set_id: String,
    pub prompt_strategies: Vec<SfxPromptStrategy>,
    pub frozen_seeds: Vec<u32>,
    pub expected_trial_count: usize,
    pub allow_seed_extension: bool,
    pub trials: Vec<SfxStageATrialPlanV1>,
    pub real_run_authorized: bool,
    pub qualification_granted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SfxStageATrialPlanV1 {
    pub trial_id: String,
    pub ordinal: usize,
    pub category: SfxCategory,
    pub scenario_id: String,
    pub intent_sha256: String,
    pub prompt_strategy: SfxPromptStrategy,
    pub seed: u32,
    pub qualification_granted: bool,
}

/// Provider-neutral, path-free preparation state safe for Desktop/IPC/MCP readers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SfxStageAPreparationV1 {
    pub schema_version: String,
    pub suite_id: String,
    pub suite_sha256: String,
    pub plan_id: String,
    pub plan_sha256: String,
    pub categories: Vec<SfxStageACategoryPreparationV1>,
    pub strategy_count: usize,
    pub seed_count: usize,
    pub expected_trial_count: usize,
    pub blocker_codes: Vec<String>,
    pub real_run_authorized: bool,
    pub qualification_granted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SfxStageACategoryPreparationV1 {
    pub category: SfxCategory,
    pub scenario_ids: Vec<String>,
    pub scenario_count: usize,
    pub trial_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SfxQualificationPreparationErrorCode {
    Decode,
    Contract,
    Hash,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SfxQualificationPreparationError {
    pub code: SfxQualificationPreparationErrorCode,
    pub field: &'static str,
    pub message: String,
}

impl fmt::Display for SfxQualificationPreparationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.field, self.message)
    }
}

impl std::error::Error for SfxQualificationPreparationError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SfxQualificationPreparationService {
    suite: SfxStageASuiteV1,
    plan: SfxStageAPlanV1,
    preparation: SfxStageAPreparationV1,
}

impl SfxQualificationPreparationService {
    /// Loads and validates the immutable Stage A fixture, then compiles its exact Cartesian plan.
    /// No model, GPU, filesystem output, evidence, route, or qualification state is touched.
    pub fn from_embedded_suite() -> Result<Self, SfxQualificationPreparationError> {
        let suite: SfxStageASuiteV1 =
            serde_json::from_str(EMBEDDED_STAGE_A_SUITE).map_err(|error| {
                preparation_error(
                    SfxQualificationPreparationErrorCode::Decode,
                    "suite",
                    format!("embedded Stage A suite failed strict decode: {error}"),
                )
            })?;
        validate_suite(&suite)?;

        let suite_sha256 = qualification_hash("suite", &suite)?;
        require(
            suite_sha256 == SFX_STAGE_A_SUITE_SHA256,
            "suite",
            "must match the frozen cross-language Stage A suite hash",
        )?;
        let plan = compile_plan(&suite, suite_sha256.clone())?;
        validate_plan(&suite, &plan)?;
        let plan_sha256 = qualification_hash("plan", &plan)?;
        require(
            plan_sha256 == SFX_STAGE_A_PLAN_SHA256,
            "plan",
            "must match the frozen cross-language Stage A plan hash",
        )?;
        let preparation = public_preparation(&suite, &plan, suite_sha256, plan_sha256);

        Ok(Self {
            suite,
            plan,
            preparation,
        })
    }

    #[must_use]
    pub fn suite(&self) -> &SfxStageASuiteV1 {
        &self.suite
    }

    #[must_use]
    pub fn internal_plan(&self) -> &SfxStageAPlanV1 {
        &self.plan
    }

    #[must_use]
    pub fn public_preparation(&self) -> &SfxStageAPreparationV1 {
        &self.preparation
    }
}

fn validate_suite(suite: &SfxStageASuiteV1) -> Result<(), SfxQualificationPreparationError> {
    require(
        suite.schema_version == SFX_STAGE_A_SCHEMA_VERSION,
        "schema_version",
        "must equal 1.0.0",
    )?;
    validate_id("suite_id", &suite.suite_id)?;
    require(
        suite.phase == "prompt_diagnostic",
        "phase",
        "must equal prompt_diagnostic",
    )?;
    require(
        suite
            .categories
            .iter()
            .map(|group| group.category)
            .collect::<Vec<_>>()
            == [
                SfxCategory::Ui,
                SfxCategory::Impact,
                SfxCategory::Foley,
                SfxCategory::Ambience,
            ],
        "categories",
        "must contain ui, impact, foley, ambience exactly once in canonical order",
    )?;
    require(
        suite.prompt_strategies
            == [
                SfxPromptStrategy::OfficialCaptionShort,
                SfxPromptStrategy::StructuredPhysicalEvent,
            ],
        "prompt_strategies",
        "must contain the two Stage A strategies in canonical order",
    )?;
    validate_id("frozen_seed_set_id", &suite.frozen_seed_set_id)?;
    require(
        suite.seed_count == SFX_STAGE_A_SEED_COUNT,
        "seed_count",
        "must equal 3",
    )?;
    require(
        suite.expected_trial_count == SFX_STAGE_A_EXPECTED_TRIAL_COUNT,
        "expected_trial_count",
        "must equal 48",
    )?;
    require(
        !suite.allow_seed_extension,
        "allow_seed_extension",
        "must remain false",
    )?;
    require(
        !suite.qualification_granted,
        "qualification_granted",
        "must remain false",
    )?;

    let mut scenario_ids = HashSet::new();
    let mut intent_hashes = HashSet::new();
    for group in &suite.categories {
        require(
            group.scenarios.len() == 2,
            "categories.scenarios",
            "each category must contain exactly two scenarios",
        )?;
        for scenario in &group.scenarios {
            validate_id("scenario_id", &scenario.scenario_id)?;
            require(
                scenario_ids.insert(scenario.scenario_id.as_str()),
                "scenario_id",
                "must be globally unique",
            )?;
            scenario.intent.validate().map_err(|error| {
                preparation_error(
                    SfxQualificationPreparationErrorCode::Contract,
                    "intent",
                    format!("scenario {} is invalid: {error}", scenario.scenario_id),
                )
            })?;
            require(
                scenario.intent.category == group.category,
                "intent.category",
                "must match its category group",
            )?;
            let intent_hash = qualification_hash("intent", &scenario.intent)?;
            require(
                intent_hashes.insert(intent_hash),
                "intent",
                "canonical intent content must be globally unique",
            )?;
        }
    }
    Ok(())
}

fn compile_plan(
    suite: &SfxStageASuiteV1,
    suite_sha256: String,
) -> Result<SfxStageAPlanV1, SfxQualificationPreparationError> {
    let mut trials = Vec::with_capacity(SFX_STAGE_A_EXPECTED_TRIAL_COUNT);
    for group in &suite.categories {
        for scenario in &group.scenarios {
            let intent_sha256 = qualification_hash("intent", &scenario.intent)?;
            for strategy in &suite.prompt_strategies {
                for seed in FROZEN_STAGE_A_SEEDS {
                    let ordinal = trials.len() + 1;
                    trials.push(SfxStageATrialPlanV1 {
                        trial_id: format!("stage-a-trial-{ordinal:02}"),
                        ordinal,
                        category: group.category,
                        scenario_id: scenario.scenario_id.clone(),
                        intent_sha256: intent_sha256.clone(),
                        prompt_strategy: *strategy,
                        seed,
                        qualification_granted: false,
                    });
                }
            }
        }
    }
    Ok(SfxStageAPlanV1 {
        schema_version: SFX_STAGE_A_SCHEMA_VERSION.to_owned(),
        plan_id: STAGE_A_PLAN_ID.to_owned(),
        suite_id: suite.suite_id.clone(),
        suite_sha256,
        frozen_seed_set_id: suite.frozen_seed_set_id.clone(),
        prompt_strategies: suite.prompt_strategies.clone(),
        frozen_seeds: FROZEN_STAGE_A_SEEDS.to_vec(),
        expected_trial_count: SFX_STAGE_A_EXPECTED_TRIAL_COUNT,
        allow_seed_extension: false,
        trials,
        real_run_authorized: false,
        qualification_granted: false,
    })
}

fn validate_plan(
    suite: &SfxStageASuiteV1,
    plan: &SfxStageAPlanV1,
) -> Result<(), SfxQualificationPreparationError> {
    require(
        plan.schema_version == SFX_STAGE_A_SCHEMA_VERSION,
        "plan.schema_version",
        "must equal 1.0.0",
    )?;
    require(
        plan.plan_id == STAGE_A_PLAN_ID,
        "plan.plan_id",
        "must equal the frozen Stage A plan id",
    )?;
    require(
        plan.suite_id == suite.suite_id,
        "plan.suite_id",
        "must bind the compiled suite",
    )?;
    require(
        plan.frozen_seed_set_id == suite.frozen_seed_set_id,
        "plan.frozen_seed_set_id",
        "must bind the suite frozen seed-set identity",
    )?;
    require(
        plan.suite_sha256 == qualification_hash("suite", suite)?,
        "plan.suite_sha256",
        "must bind the canonical suite",
    )?;
    require(
        plan.frozen_seeds == FROZEN_STAGE_A_SEEDS,
        "plan.frozen_seeds",
        "must equal the frozen shared seed set",
    )?;
    require(
        plan.prompt_strategies == suite.prompt_strategies,
        "plan.prompt_strategies",
        "must equal the suite strategies",
    )?;
    require(
        plan.trials.len() == SFX_STAGE_A_EXPECTED_TRIAL_COUNT,
        "plan.trials",
        "must contain exactly 48 trials",
    )?;
    require(
        plan.expected_trial_count == plan.trials.len(),
        "plan.expected_trial_count",
        "must equal the materialized trial count",
    )?;
    require(
        !plan.allow_seed_extension,
        "plan.allow_seed_extension",
        "must remain false",
    )?;
    require(
        !plan.real_run_authorized,
        "plan.real_run_authorized",
        "offline preparation cannot authorize a real run",
    )?;
    require(
        !plan.qualification_granted,
        "plan.qualification_granted",
        "offline preparation cannot grant qualification",
    )?;

    let mut expected_trial_keys = HashSet::new();
    for group in &suite.categories {
        for scenario in &group.scenarios {
            let intent_sha256 = qualification_hash("intent", &scenario.intent)?;
            for strategy in &suite.prompt_strategies {
                for seed in FROZEN_STAGE_A_SEEDS {
                    expected_trial_keys.insert(format!(
                        "{:?}|{}|{}|{:?}|{}",
                        group.category, scenario.scenario_id, intent_sha256, strategy, seed
                    ));
                }
            }
        }
    }

    let mut trial_ids = HashSet::new();
    let mut trial_keys = HashSet::new();
    for (index, trial) in plan.trials.iter().enumerate() {
        require(
            trial.ordinal == index + 1,
            "plan.trials.ordinal",
            "must be contiguous and one-based",
        )?;
        require(
            trial_ids.insert(trial.trial_id.as_str()),
            "plan.trials.trial_id",
            "must be unique",
        )?;
        let trial_key = format!(
            "{:?}|{}|{}|{:?}|{}",
            trial.category,
            trial.scenario_id,
            trial.intent_sha256,
            trial.prompt_strategy,
            trial.seed
        );
        require(
            trial_keys.insert(trial_key),
            "plan.trials",
            "must contain each scenario/strategy/seed combination exactly once",
        )?;
        require(
            !trial.qualification_granted,
            "plan.trials.qualification_granted",
            "must remain false",
        )?;
    }
    require(
        trial_keys == expected_trial_keys,
        "plan.trials",
        "must close the exact Stage A Cartesian product",
    )
}

fn public_preparation(
    suite: &SfxStageASuiteV1,
    plan: &SfxStageAPlanV1,
    suite_sha256: String,
    plan_sha256: String,
) -> SfxStageAPreparationV1 {
    let categories = suite
        .categories
        .iter()
        .map(|group| SfxStageACategoryPreparationV1 {
            category: group.category,
            scenario_ids: group
                .scenarios
                .iter()
                .map(|scenario| scenario.scenario_id.clone())
                .collect(),
            scenario_count: group.scenarios.len(),
            trial_count: group.scenarios.len()
                * plan.prompt_strategies.len()
                * plan.frozen_seeds.len(),
        })
        .collect();
    SfxStageAPreparationV1 {
        schema_version: SFX_STAGE_A_SCHEMA_VERSION.to_owned(),
        suite_id: suite.suite_id.clone(),
        suite_sha256,
        plan_id: plan.plan_id.clone(),
        plan_sha256,
        categories,
        strategy_count: plan.prompt_strategies.len(),
        seed_count: plan.frozen_seeds.len(),
        expected_trial_count: plan.trials.len(),
        blocker_codes: vec![
            "SFX_STAGE_A_REAL_RUN_NOT_AUTHORIZED".to_owned(),
            "SFX_STAGE_A_HUMAN_REVIEW_PENDING".to_owned(),
        ],
        real_run_authorized: false,
        qualification_granted: false,
    }
}

fn qualification_hash<T: Serialize>(
    field: &'static str,
    value: &T,
) -> Result<String, SfxQualificationPreparationError> {
    canonical_sha256(value).map_err(|error| {
        preparation_error(
            SfxQualificationPreparationErrorCode::Hash,
            field,
            format!("canonical hash failed: {error}"),
        )
    })
}

fn validate_id(field: &'static str, value: &str) -> Result<(), SfxQualificationPreparationError> {
    let mut chars = value.chars();
    let valid_first = chars
        .next()
        .is_some_and(|character| character.is_ascii_lowercase() || character.is_ascii_digit());
    let valid_rest = chars.all(|character| {
        character.is_ascii_lowercase()
            || character.is_ascii_digit()
            || matches!(character, '.' | '_' | '-')
    });
    require(
        value.len() <= 128 && valid_first && valid_rest,
        field,
        "must be a lowercase safe identifier up to 128 bytes",
    )
}

fn require(
    condition: bool,
    field: &'static str,
    message: &'static str,
) -> Result<(), SfxQualificationPreparationError> {
    if condition {
        Ok(())
    } else {
        Err(preparation_error(
            SfxQualificationPreparationErrorCode::Contract,
            field,
            message,
        ))
    }
}

fn preparation_error(
    code: SfxQualificationPreparationErrorCode,
    field: &'static str,
    message: impl Into<String>,
) -> SfxQualificationPreparationError {
    SfxQualificationPreparationError {
        code,
        field,
        message: message.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_suite_compiles_exact_deterministic_stage_a_cartesian_plan() {
        let first = SfxQualificationPreparationService::from_embedded_suite().expect("first plan");
        let second =
            SfxQualificationPreparationService::from_embedded_suite().expect("second plan");

        assert_eq!(first.internal_plan().trials.len(), 48);
        assert_eq!(first.internal_plan().frozen_seeds, FROZEN_STAGE_A_SEEDS);
        assert_eq!(first.internal_plan(), second.internal_plan());
        assert_eq!(first.public_preparation(), second.public_preparation());
        for category in &first.public_preparation().categories {
            assert_eq!(category.scenario_count, 2);
            assert_eq!(category.trial_count, 12);
        }
        for scenario in first
            .suite()
            .categories
            .iter()
            .flat_map(|group| &group.scenarios)
        {
            let trials = first
                .internal_plan()
                .trials
                .iter()
                .filter(|trial| trial.scenario_id == scenario.scenario_id)
                .collect::<Vec<_>>();
            assert_eq!(trials.len(), 6);
            assert_eq!(
                trials
                    .iter()
                    .map(|trial| trial.seed)
                    .collect::<HashSet<_>>()
                    .len(),
                3
            );
            assert_eq!(
                trials
                    .iter()
                    .map(|trial| trial.prompt_strategy)
                    .collect::<HashSet<_>>()
                    .len(),
                2
            );
        }
    }

    #[test]
    fn suite_rejects_category_order_duplicate_scenarios_and_seed_extension() {
        let service = SfxQualificationPreparationService::from_embedded_suite().expect("suite");

        let mut reordered = service.suite().clone();
        reordered.categories.swap(0, 1);
        assert!(validate_suite(&reordered).is_err());

        let mut duplicate = service.suite().clone();
        duplicate.categories[0].scenarios[1] = duplicate.categories[0].scenarios[0].clone();
        assert!(validate_suite(&duplicate).is_err());

        let mut extension = service.suite().clone();
        extension.allow_seed_extension = true;
        assert!(validate_suite(&extension).is_err());
    }

    #[test]
    fn suite_rejects_intent_category_and_loop_semantic_drift() {
        let service = SfxQualificationPreparationService::from_embedded_suite().expect("suite");

        let mut category_drift = service.suite().clone();
        category_drift.categories[0].scenarios[0].intent.category = SfxCategory::Impact;
        assert!(validate_suite(&category_drift).is_err());

        let mut loop_drift = service.suite().clone();
        loop_drift.categories[3].scenarios[0]
            .intent
            .design
            .temporal
            .r#loop = false;
        assert!(validate_suite(&loop_drift).is_err());
    }

    #[test]
    fn plan_rejects_trial_extension_seed_mutation_and_authority_escalation() {
        let service = SfxQualificationPreparationService::from_embedded_suite().expect("suite");

        let mut extended = service.internal_plan().clone();
        extended.trials.push(extended.trials[0].clone());
        assert!(validate_plan(service.suite(), &extended).is_err());

        let mut new_seed = service.internal_plan().clone();
        new_seed.trials[0].seed = 999_983;
        assert!(validate_plan(service.suite(), &new_seed).is_err());

        let mut rebound_seed_set = service.internal_plan().clone();
        rebound_seed_set.frozen_seed_set_id = "replacement-seeds".to_owned();
        assert!(validate_plan(service.suite(), &rebound_seed_set).is_err());

        let mut authorized = service.internal_plan().clone();
        authorized.real_run_authorized = true;
        assert!(validate_plan(service.suite(), &authorized).is_err());

        let mut qualified = service.internal_plan().clone();
        qualified.qualification_granted = true;
        assert!(validate_plan(service.suite(), &qualified).is_err());
    }

    #[test]
    fn public_preparation_is_path_provider_prompt_and_seed_free() {
        let service = SfxQualificationPreparationService::from_embedded_suite().expect("suite");
        let json = serde_json::to_string(service.public_preparation()).expect("serialize");
        let lowercase = json.to_ascii_lowercase();

        for forbidden in [
            "104729",
            "130363",
            "155921",
            "provider",
            "model",
            "runtime",
            "gpu",
            "path",
            "prompt",
            "steps",
            "cfg",
            "sampler",
            "checkpoint",
            "audio",
        ] {
            assert!(
                !lowercase.contains(forbidden),
                "leaked public token: {forbidden}"
            );
        }
        assert!(lowercase.contains("sfx_stage_a_real_run_not_authorized"));
        assert!(!service.public_preparation().real_run_authorized);
        assert!(!service.public_preparation().qualification_granted);
    }

    #[test]
    fn strict_suite_decode_rejects_unknown_and_missing_fields() {
        let mut value: serde_json::Value =
            serde_json::from_str(EMBEDDED_STAGE_A_SUITE).expect("fixture");
        value
            .as_object_mut()
            .expect("object")
            .insert("future".to_owned(), serde_json::json!(true));
        assert!(serde_json::from_value::<SfxStageASuiteV1>(value).is_err());

        let mut missing: serde_json::Value =
            serde_json::from_str(EMBEDDED_STAGE_A_SUITE).expect("fixture");
        missing
            .as_object_mut()
            .expect("object")
            .remove("qualification_granted");
        assert!(serde_json::from_value::<SfxStageASuiteV1>(missing).is_err());
    }
}
