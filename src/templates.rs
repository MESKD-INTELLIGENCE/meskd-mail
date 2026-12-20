use serde::Serialize;

#[derive(Serialize)]
pub struct MailTemplate {
    pub id: &'static str,
    pub label: &'static str,
    pub subject: &'static str,
    pub body: &'static str,
}

pub const TEMPLATES: &[MailTemplate] = &[
    MailTemplate {
        id: "general-reply",
        label: "General reply (general)",
        subject: "Re: Your message",
        body: "Hello,\n\nThank you for reaching out. We have received your message and will follow up with details shortly.\n\nBest regards,\nMeskd",
    },
    MailTemplate {
        id: "security-ack",
        label: "Security report receipt (security)",
        subject: "Security report received",
        body: "Hello,\n\nThank you for reporting this issue responsibly. We have logged your report and started our review.\n\nWe will send an initial update within three business days.\n\nBest regards,\nSecurity",
    },
    MailTemplate {
        id: "support-triage",
        label: "Support triage (support)",
        subject: "Re: Support request",
        body: "Hello,\n\nWe have received your support request. To investigate quickly, please confirm:\n\n1. Product or tool version\n2. Steps to reproduce\n3. Relevant error text or timestamp (UTC)\n\nBest regards,\nSupport",
    },
    MailTemplate {
        id: "beta-invite",
        label: "Beta invite (beta)",
        subject: "Beta access details",
        body: "Hello,\n\nThanks for requesting beta access. Access is free during the beta.\n\nReply to this message to confirm which runtime you use and we will send your onboarding details.\n\nBest regards,\nBeta Team",
    },
    MailTemplate {
        id: "privacy-ack",
        label: "Privacy / GDPR request (privacy)",
        subject: "Privacy request received",
        body: "Hello,\n\nWe have received your data protection request under the GDPR. We will respond within one month in accordance with applicable law.\n\nIf we need to confirm your identity before acting on the request, we will write back from this address.\n\nBest regards,\nPrivacy",
    },
    MailTemplate {
        id: "legal-ack",
        label: "Legal notice receipt (legal)",
        subject: "Notice received",
        body: "Hello,\n\nWe confirm receipt of your correspondence. It has been logged for review and we will respond in writing.\n\nBest regards,\nMeskd",
    },
];

pub fn default_template_for_address(address: &str) -> Option<&'static str> {
    let local = address.split('@').next().unwrap_or("").to_ascii_lowercase();
    match local.as_str() {
        "security" => Some("security-ack"),
        "support" => Some("support-triage"),
        "obscurion" => Some("beta-invite"),
        "privacy" => Some("privacy-ack"),
        "legal" => Some("legal-ack"),
        "contact" => Some("general-reply"),
        _ => None,
    }
}
