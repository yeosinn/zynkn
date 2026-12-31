//! Agentic security boundaries for ZynkN (anti prompt-injection + HITL gating).

use serde::{Deserialize, Serialize};

/// Marks text extracted from any web page as untrusted data.
/// Callers cannot implicitly convert this into system instructions or elevated permissions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UntrustedContent {
    pub origin_domain: String,
    text: String,
}

impl UntrustedContent {
    pub fn from_web(origin_domain: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            origin_domain: origin_domain.into(),
            text: text.into(),
        }
    }

    pub fn as_untrusted_text(&self) -> &str {
        &self.text
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RiskLevel {
    ReadOnly,
    Navigation,
    FormEdit,
    SensitiveSubmission,
    FinancialOrCredential,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionRequest {
    pub domain: String,
    pub summary: String,
    pub risk: RiskLevel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PermissionDecision {
    Allow,
    RequireHumanApproval,
    Deny,
}

#[derive(Debug, Clone, Default)]
pub struct SecurityPolicy {
    pub blocked_domains: Vec<String>,
}

impl SecurityPolicy {
    pub fn evaluate(&self, request: &ActionRequest) -> PermissionDecision {
        if self
            .blocked_domains
            .iter()
            .any(|d| request.domain == *d || request.domain.ends_with(&format!(".{d}")))
        {
            return PermissionDecision::Deny;
        }
        match request.risk {
            RiskLevel::ReadOnly | RiskLevel::Navigation => PermissionDecision::Allow,
            RiskLevel::FormEdit
            | RiskLevel::SensitiveSubmission
            | RiskLevel::FinancialOrCredential => PermissionDecision::RequireHumanApproval,
        }
    }
}
