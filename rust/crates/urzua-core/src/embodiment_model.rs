//! The declared `Embodiment` vocabulary (MILE-144): which state names a
//! repository's evidence computes to, in what order, and which of them assert
//! that work was built.
//!
//! The engine computes a record's state from its evidence (ADR-18): drift
//! overrides everything, otherwise the highest tier with evidence of its kind
//! wins, and no evidence at all computes to the `none` state. Which names those
//! states carry is repository configuration, not engine policy (ADR-64). A
//! repository that declares nothing gets the built-in vocabulary below, so its
//! output is unchanged.
//!
//! ```yaml
//! embodiment:
//!   drift: Drift detected
//!   tiers:                       # highest first
//!     - {state: Verified, evidence: test, claims_built: true}
//!     - {state: Implemented, evidence: code, claims_built: true}
//!     - {state: Specified, evidence: spec}
//!   none: Not started
//! ```
//!
//! `evidence` is the category of `Realized-by` locator (`test:`, `code:`,
//! `spec:`) or citing source comment that lifts a record to the tier. Any other
//! name (`evidence: result`) declares a further category, which every record
//! type may then cite as `result:<path>` (`MILE-405`). A state a
//! human sets that no evidence can compute (`Deprecated`) is not declared here;
//! it is the `sticky_states` option of `embodiment.consistency` (MILE-148).

use serde::{Deserialize, Serialize};

/// The category of evidence that lifts a record to a tier: one of the four
/// built-in categories, or a further one a repository declares by naming it as
/// a tier's `evidence` (`MILE-405`, `ADR-111`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Evidence {
    Test,
    Code,
    Spec,
    /// A tracked record's file, cited by its path.
    Record,
    /// A category the `embodiment` declaration names, read like any locator
    /// and never run.
    Declared(String),
}

impl Evidence {
    pub fn as_str(&self) -> &str {
        match self {
            Evidence::Test => "test",
            Evidence::Code => "code",
            Evidence::Spec => "spec",
            Evidence::Record => "record",
            Evidence::Declared(name) => name,
        }
    }

    /// The category a `Realized-by` prefix names, built-in or not.
    pub fn from_name(name: &str) -> Evidence {
        match name {
            "test" => Evidence::Test,
            "code" => Evidence::Code,
            "spec" => Evidence::Spec,
            "record" => Evidence::Record,
            other => Evidence::Declared(other.to_string()),
        }
    }
}

impl Serialize for Evidence {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for Evidence {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let name = String::deserialize(d)?;
        if !crate::locator::is_category_name(&name) {
            return Err(serde::de::Error::custom(format!(
                "'{name}' is not an evidence category name: a lowercase letter, then lowercase letters, digits, '-' or '_'"
            )));
        }
        Ok(Evidence::from_name(&name))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TierDecl {
    pub state: String,
    pub evidence: Evidence,
    /// The state asserts that the work was built, so a record whose type has
    /// not been accepted cannot state it and a record stating it with no
    /// evidence at all is judged (MILE-138, MILE-161).
    #[serde(default)]
    pub claims_built: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EmbodimentDecl {
    /// The alarm state; overrides every tier when a cited file has drifted.
    pub drift: String,
    /// Highest tier first.
    pub tiers: Vec<TierDecl>,
    /// The state computed from no evidence.
    pub none: String,
}

impl Default for EmbodimentDecl {
    fn default() -> Self {
        let tier = |state: &str, evidence, claims_built| TierDecl {
            state: state.to_string(),
            evidence,
            claims_built,
        };
        EmbodimentDecl {
            drift: "Drift detected".to_string(),
            tiers: vec![
                tier("Verified", Evidence::Test, true),
                tier("Implemented", Evidence::Code, true),
                tier("Specified", Evidence::Spec, false),
            ],
            none: "Not started".to_string(),
        }
    }
}

impl EmbodimentDecl {
    pub fn is_default(&self) -> bool {
        *self == EmbodimentDecl::default()
    }

    /// The state evidence computes to. `has` says whether any evidence of a
    /// category exists (locators and citing comments alike).
    pub fn state_for(&self, drifted: bool, has: impl Fn(&Evidence) -> bool) -> &str {
        if drifted {
            return &self.drift;
        }
        self.tiers
            .iter()
            .find(|t| has(&t.evidence))
            .map_or(self.none.as_str(), |t| t.state.as_str())
    }

    /// Every state `state_for` can return, drift first.
    pub fn computed_states(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.drift.as_str()).chain(self.evidence_states())
    }

    /// The states evidence computes to when nothing has drifted: the tiers in
    /// order, then `none`.
    pub fn evidence_states(&self) -> impl Iterator<Item = &str> {
        self.tiers
            .iter()
            .map(|t| t.state.as_str())
            .chain(std::iter::once(self.none.as_str()))
    }

    pub fn is_computed(&self, state: &str) -> bool {
        self.computed_states().any(|s| s == state)
    }

    /// Whether `state` asserts the work was built.
    pub fn claims_built(&self, state: &str) -> bool {
        self.tiers
            .iter()
            .any(|t| t.claims_built && t.state == state)
    }

    pub fn is_drift(&self, state: &str) -> bool {
        self.drift == state
    }

    /// Whether a `Realized-by` prefix names evidence: a built-in category, or
    /// one a tier declares.
    pub fn knows_category(&self, name: &str) -> bool {
        crate::locator::CATEGORIES.contains(&name)
            || self.tiers.iter().any(|t| t.evidence.as_str() == name)
    }

    /// The categories this declaration adds to the built-in ones, in tier order.
    pub fn declared_categories(&self) -> impl Iterator<Item = &str> {
        self.tiers.iter().filter_map(|t| match &t.evidence {
            Evidence::Declared(name) => Some(name.as_str()),
            _ => None,
        })
    }

    /// A half-reading would be a vocabulary that silently never matches
    /// (ADR-7), so a bad declaration fails the load.
    pub fn validate(&self) -> Result<(), String> {
        if self.tiers.is_empty() {
            return Err("`tiers` must list at least one tier".into());
        }
        // With none marked, `embodiment.requires-accepted-status` and the
        // no-evidence claim check could never fire: a silent no-op (ADR-7).
        if !self.tiers.iter().any(|t| t.claims_built) {
            return Err("no tier sets `claims_built: true`, so a record could never be held to claiming built work; mark the tiers that say the work was built".into());
        }
        let mut seen: Vec<&str> = Vec::new();
        for state in self.computed_states() {
            if state.trim().is_empty() {
                return Err("a state name is blank".into());
            }
            if state != state.trim() {
                return Err(format!(
                    "state '{state}' has leading or trailing whitespace"
                ));
            }
            if crate::status_model::breaks_a_line(state) {
                return Err(format!(
                    "state {state:?} holds a line break or another control character: a state is written on one line of a record's header"
                ));
            }
            if seen.contains(&state) {
                return Err(format!(
                    "state '{state}' is declared twice; each of `drift`, `none` and every tier needs its own name"
                ));
            }
            seen.push(state);
        }
        let mut kinds: Vec<&Evidence> = Vec::new();
        for t in &self.tiers {
            if kinds.contains(&&t.evidence) {
                return Err(format!(
                    "two tiers use `evidence: {}`; a category of evidence lifts a record to one tier",
                    t.evidence.as_str()
                ));
            }
            kinds.push(&t.evidence);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_orders_test_over_code_over_spec() {
        let d = EmbodimentDecl::default();
        let all = |_: &Evidence| true;
        assert_eq!(d.state_for(false, all), "Verified");
        assert_eq!(
            d.state_for(false, |e| matches!(e, Evidence::Code | Evidence::Spec)),
            "Implemented"
        );
        assert_eq!(d.state_for(false, |e| *e == Evidence::Spec), "Specified");
        assert_eq!(d.state_for(false, |_| false), "Not started");
        assert_eq!(d.state_for(true, all), "Drift detected");
    }

    #[test]
    fn default_is_valid_and_claims_the_two_built_tiers() {
        let d = EmbodimentDecl::default();
        d.validate().unwrap();
        assert!(d.claims_built("Verified") && d.claims_built("Implemented"));
        assert!(!d.claims_built("Specified") && !d.claims_built("Drift detected"));
        assert!(d.is_default());
    }

    #[test]
    fn a_tier_may_declare_a_category_beyond_the_built_in_ones() {
        let d: EmbodimentDecl = yaml_serde::from_str(
            "drift: D\nnone: N\ntiers:\n  - {state: Evaluated, evidence: result, claims_built: true}\n  - {state: Verified, evidence: test}\n",
        )
        .unwrap();
        d.validate().unwrap();
        assert_eq!(d.tiers[0].evidence, Evidence::Declared("result".into()));
        assert_eq!(d.tiers[1].evidence, Evidence::Test);
        assert!(d.knows_category("result") && d.knows_category("record"));
        assert!(!d.knows_category("results"));
        assert_eq!(d.declared_categories().collect::<Vec<_>>(), ["result"]);
        for bad in ["Result", "re sult", "", "9x"] {
            let yaml = format!("drift: D\nnone: N\ntiers:\n  - {{state: E, evidence: '{bad}'}}\n");
            assert!(
                yaml_serde::from_str::<EmbodimentDecl>(&yaml).is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn duplicate_names_and_evidence_are_refused() {
        let d = EmbodimentDecl {
            none: "Verified".into(),
            ..Default::default()
        };
        assert!(d.validate().unwrap_err().contains("twice"));
        let mut d = EmbodimentDecl::default();
        d.tiers[1].evidence = Evidence::Test;
        assert!(d.validate().unwrap_err().contains("evidence"));
        let mut d = EmbodimentDecl::default();
        d.tiers.clear();
        assert!(d.validate().unwrap_err().contains("tiers"));
        let mut d = EmbodimentDecl::default();
        for t in &mut d.tiers {
            t.claims_built = false;
        }
        assert!(d.validate().unwrap_err().contains("claims_built"));
        let d = EmbodimentDecl {
            drift: " Stale".into(),
            ..Default::default()
        };
        assert!(d.validate().unwrap_err().contains("whitespace"));
        let d = EmbodimentDecl {
            none: " ".into(),
            ..Default::default()
        };
        assert!(d.validate().unwrap_err().contains("blank"));
    }
}
