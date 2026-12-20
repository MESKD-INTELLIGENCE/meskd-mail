pub struct MailTemplate {
    pub id: &'static str,
    pub label: &'static str,
    pub subject: &'static str,
    pub body: &'static str,
}

pub const TEMPLATES: &[MailTemplate] = &[
    MailTemplate {
        id: "general-reply",
        label: "General reply",
        subject: "Re: Your message",
        body: "Hello,\n\nThank you for writing in. We have received your message and will follow up shortly.\n\nBest regards,",
    },
    MailTemplate {
        id: "security-ack",
        label: "Security report receipt",
        subject: "Security report received",
        body: "Hello,\n\nThank you for reporting this issue responsibly. We have logged your report and started our review.\n\nWe will send an initial update within three business days.\n\nBest regards,",
    },
    MailTemplate {
        id: "support-triage",
        label: "Support triage",
        subject: "Re: Support request",
        body: "Hello,\n\nWe have received your support request. To investigate quickly, please confirm:\n\n1. Version or environment\n2. Steps to reproduce\n3. Relevant error text or timestamp (UTC)\n\nBest regards,",
    },
    MailTemplate {
        id: "privacy-ack",
        label: "Privacy request receipt",
        subject: "Privacy request received",
        body: "Hello,\n\nWe have received your data protection request. We will review and respond within the statutory timeframe.\n\nBest regards,",
    },
    MailTemplate {
        id: "legal-ack",
        label: "Legal notice receipt",
        subject: "Notice received",
        body: "Hello,\n\nWe confirm receipt of your correspondence. It has been logged for review and we will respond in writing.\n\nBest regards,",
    },
];

pub fn find_template(id: &str) -> Option<&'static MailTemplate> {
    TEMPLATES.iter().find(|item| item.id == id)
}

pub fn default_template_for_address(address: &str) -> Option<&'static str> {
    let local = address.split('@').next().unwrap_or("").to_ascii_lowercase();
    match local.as_str() {
        "security" => Some("security-ack"),
        "support" => Some("support-triage"),
        "privacy" => Some("privacy-ack"),
        "legal" => Some("legal-ack"),
        "contact" => Some("general-reply"),
        _ => None,
    }
}
