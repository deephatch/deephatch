//! Fixed UI copy for the synthetic preview. Source IDs are parser metadata
//! only. The evidence and limits are recorded in the category coverage spec.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Category {
    Login,
    SecureNote,
    CreditCard,
    Identity,
    Password,
    Document,
    ApiCredential,
    BankAccount,
    CryptoWallet,
    Database,
    DriverLicense,
    EmailAccount,
    MedicalRecord,
    Membership,
    OutdoorLicense,
    Passport,
    RewardProgram,
    SshKey,
    Server,
    SocialSecurityNumber,
    SoftwareLicense,
    WirelessRouter,
    Custom,
    #[default]
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExampleField {
    pub label: &'static str,
    pub value: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Coverage {
    /// Fixed guide illustrations only. Never populated from a source item.
    pub examples: &'static [ExampleField],
    pub category: Category,
    pub label: &'static str,
    /// Verified source code for inventory only. Never use this as a UI label.
    pub source_id: Option<&'static str>,
    pub display: &'static str,
    pub creation: &'static str,
    pub preservation: &'static str,
    pub backend: &'static str,
    pub action: &'static str,
}

impl Category {
    pub fn from_source_id(code: &str) -> Self {
        CATEGORIES
            .iter()
            .find(|row| row.source_id == Some(code))
            .map_or(Self::Unknown, |row| row.category)
    }

    pub fn coverage(self) -> &'static Coverage {
        &CATEGORIES[self as usize]
    }

    pub const fn sample_creatable(self) -> bool {
        match self {
            Custom | Unknown => false,
            Login | SecureNote | CreditCard | Identity | Password | Document | ApiCredential
            | BankAccount | CryptoWallet | Database | DriverLicense | EmailAccount
            | MedicalRecord | Membership | OutdoorLicense | Passport | RewardProgram | SshKey
            | Server | SocialSecurityNumber | SoftwareLicense | WirelessRouter => true,
        }
    }
}

const fn row(
    category: Category,
    label: &'static str,
    source_id: Option<&'static str>,
    backend: &'static str,
    action: &'static str,
) -> Coverage {
    let display = match category {
        Category::SecureNote | Category::CreditCard | Category::Identity => {
            "Offline sample with explicit reveal"
        }
        Category::CryptoWallet => {
            "Masked offline sample with explicit reveal · unverified category ID"
        }
        Category::Custom => "Guide example only · unverified category ID",
        Category::Unknown => "Unclassified count only",
        _ => "Masked offline sample with explicit reveal",
    };
    let creation = match category {
        Document | CryptoWallet | MedicalRecord | SshKey => "Session only · metadata only",
        _ if category.sample_creatable() => "Session only",
        _ => "Unavailable",
    };
    let preservation = match category {
        Category::Login => "Built-in example only · title, inert site, username and password",
        Category::SecureNote => {
            "Preview title and note candidates. Only a built-in example can be added"
        }
        Category::CreditCard => "Built-in example only · holder, synthetic number and expiry",
        Category::Identity => "Built-in example only · first name, last name and synthetic email",
        _ => "Keep the source · no transfer",
    };
    Coverage {
        examples: examples(category),
        category,
        label,
        source_id,
        display,
        creation,
        preservation,
        backend,
        action,
    }
}

use Category::*;

macro_rules! fields {
    ($($label:literal => $value:literal),+ $(,)?) => {
        &[$(ExampleField { label: $label, value: $value }),+]
    };
}

// Illustrative labels, not an assertion about export schemas or item contents.
const fn examples(category: Category) -> &'static [ExampleField] {
    match category {
        Login => fields!(
            "Website" => "gallery.example.invalid",
            "Username" => "demo-visitor",
            "Password" => "Not included",
        ),
        SecureNote => fields!(
            "Title" => "Sample garden plan",
            "Section" => "Spring planting",
            "Note" => "Start basil on the windowsill",
        ),
        CreditCard => fields!(
            "Cardholder" => "Robin Example",
            "Issuer" => "Demo Credit Union",
            "Card number" => "Not included",
            "Security code" => "Not included",
        ),
        Identity => fields!(
            "Name" => "Robin Example",
            "Organization" => "Example Studio",
            "Email" => "robin@example.invalid",
        ),
        Password => fields!(
            "Label" => "Demo reading room",
            "Purpose" => "Guest access",
            "Password" => "Not included",
        ),
        Document => fields!(
            "Title" => "Sample exhibit guide",
            "Format" => "Illustrated booklet",
            "File" => "Not included",
        ),
        ApiCredential => fields!(
            "Service" => "Demo catalog",
            "Host" => "catalog.example.invalid",
            "Scope" => "Read exhibits",
            "Token" => "Not included",
        ),
        BankAccount => fields!(
            "Institution" => "Demo Credit Union",
            "Account type" => "Savings",
            "Account number" => "Not included",
            "Routing number" => "Not included",
        ),
        CryptoWallet => fields!(
            "Wallet" => "Sample sandbox wallet",
            "Network" => "Demo network",
            "Recovery phrase" => "Not included",
            "Private key" => "Not included",
        ),
        Database => fields!(
            "Database" => "Sample collections",
            "Host" => "data.example.invalid",
            "Role" => "Read only",
            "Password" => "Not included",
        ),
        DriverLicense => fields!(
            "Holder" => "Robin Example",
            "Region" => "Example Province",
            "Class" => "Passenger",
            "License number" => "Not included",
        ),
        EmailAccount => fields!(
            "Address" => "robin@example.invalid",
            "Incoming server" => "inbox.example.invalid",
            "Outgoing server" => "outbox.example.invalid",
        ),
        MedicalRecord => fields!(
            "Provider" => "Example Clinic",
            "Record type" => "Sample visit summary",
            "Clinical details" => "Not included",
        ),
        Membership => fields!(
            "Organization" => "Demo Museum",
            "Level" => "Family",
            "Member ID" => "Not included",
        ),
        OutdoorLicense => fields!(
            "Permit type" => "Day hike",
            "Region" => "Example Ridge",
            "Season" => "Summer",
            "Permit number" => "Not included",
        ),
        Passport => fields!(
            "Holder" => "Robin Example",
            "Issuing country" => "Example Republic",
            "Passport number" => "Not included",
        ),
        RewardProgram => fields!(
            "Program" => "Demo Rail Rewards",
            "Tier" => "Silver",
            "Member ID" => "Not included",
        ),
        SshKey => fields!(
            "Purpose" => "Demo repository access",
            "Host" => "code.example.invalid",
            "Fingerprint" => "Not included",
            "Private key" => "Not included",
        ),
        Server => fields!(
            "Name" => "Demo exhibit server",
            "Host" => "exhibits.example.invalid",
            "Environment" => "Sandbox",
        ),
        SocialSecurityNumber => fields!(
            "Name" => "Robin Example",
            "Issuing agency" => "Sample Benefits Office",
            "Identifier" => "Not included",
        ),
        SoftwareLicense => fields!(
            "Product" => "Sample Sketchbook",
            "Edition" => "Studio",
            "License type" => "Personal",
            "License key" => "Not included",
        ),
        WirelessRouter => fields!(
            "Network" => "Demo Workshop",
            "Location" => "Sample studio",
            "Network password" => "Not included",
            "Admin password" => "Not included",
        ),
        Custom => fields!(
            "Template" => "Sample equipment loan",
            "Equipment" => "Sketching easel",
            "Return location" => "Demo studio",
        ),
        Unknown => &[],
    }
}

/// 22 published categories plus separate guidance for custom and unknown types.
/// No row authorizes import of an actual export or creation on a server.
pub const CATEGORIES: [Coverage; 24] = [
    row(
        Login,
        "Login",
        Some("001"),
        "Login fields, URL matching and authentication support",
        "Keep original sign-in methods until you test access, including any second factor and passkeys.",
    ),
    row(
        SecureNote,
        "Secure Note",
        Some("003"),
        "Encrypted note text, sections and attachments",
        "Compare the full note, hidden fields and files before retiring the original.",
    ),
    row(
        CreditCard,
        "Credit Card",
        Some("002"),
        "Masked payment fields and protected security codes",
        "Review cardholder, number, expiry and security code separately.",
    ),
    row(
        Identity,
        "Identity",
        Some("004"),
        "Structured identity fields and repeated addresses",
        "Compare names, addresses and contact details without flattening repeated fields.",
    ),
    row(
        Password,
        "Password",
        Some("005"),
        "Standalone protected values and password history",
        "Keep the password separate until you verify the account it belongs to.",
    ),
    row(
        Document,
        "Document",
        Some("006"),
        "Encrypted file storage and verified downloads",
        "Retain the original file and verify its contents separately from the metadata.",
    ),
    row(
        ApiCredential,
        "API Credential",
        Some("112"),
        "Concealed credentials, hosts and scopes",
        "Keep tokens and their scopes together. Never put a token in a visible field.",
    ),
    row(
        BankAccount,
        "Bank Account",
        Some("101"),
        "Protected account numbers, routing and PIN fields",
        "Preserve leading zeros and keep the PIN hidden.",
    ),
    row(
        CryptoWallet,
        "Crypto Wallet",
        None,
        "Dedicated recovery phrase and private key protection",
        "Keep the wallet and recovery material in the original secure location. Never paste a seed phrase here.",
    ),
    row(
        Database,
        "Database",
        Some("102"),
        "Endpoint, database type and protected credentials",
        "Retain the connection details and credentials together in the source.",
    ),
    row(
        DriverLicense,
        "Driver License",
        Some("103"),
        "Issuer, dates and protected document numbers",
        "Keep issuer, region and validity dates with the license number.",
    ),
    row(
        EmailAccount,
        "Email Account",
        Some("111"),
        "Separate incoming and outgoing server settings",
        "Verify both mail servers, ports and their authentication methods.",
    ),
    row(
        MedicalRecord,
        "Medical Record",
        Some("113"),
        "Restricted health record fields and documents",
        "Keep clinical context, dates and linked documents in the protected source.",
    ),
    row(
        Membership,
        "Membership",
        Some("105"),
        "Member identifiers and protected PINs",
        "Keep the organization and member number linked. Protect any PIN.",
    ),
    row(
        OutdoorLicense,
        "Outdoor License",
        Some("104"),
        "License class, region and validity dates",
        "Preserve permit type, region and expiration with the original record.",
    ),
    row(
        Passport,
        "Passport",
        Some("106"),
        "Protected document numbers, issuers and dates",
        "Retain the issuing country, nationality and dates with the passport number.",
    ),
    row(
        RewardProgram,
        "Reward Program",
        Some("107"),
        "Program identifiers and protected PINs",
        "Check program, membership number and PIN separately.",
    ),
    row(
        SshKey,
        "SSH Key",
        Some("114"),
        "Protected key storage and independently verified signing",
        "Retain the original key. Verify the public fingerprint and access before retiring it.",
    ),
    row(
        Server,
        "Server",
        Some("110"),
        "Host, port and protected account references",
        "Preserve the endpoint and linked access methods together.",
    ),
    row(
        SocialSecurityNumber,
        "Social Security Number",
        Some("108"),
        "Restricted identity numbers and explicit reveal",
        "Keep the identifier hidden and linked to the correct person.",
    ),
    row(
        SoftwareLicense,
        "Software License",
        Some("100"),
        "Protected license keys and purchase metadata",
        "Retain product, version, receipt and hidden license key together.",
    ),
    row(
        WirelessRouter,
        "Wireless Router",
        Some("109"),
        "Separate network and administrator credentials",
        "Keep the network password separate from router administration access.",
    ),
    row(
        Custom,
        "Custom category",
        None,
        "Verified template schema and protected custom fields",
        "Review the original template, field order, labels and visibility. Do not flatten it into a note.",
    ),
    row(
        Unknown,
        "Unknown category",
        None,
        "Verified source identification and field mapping",
        "Keep the original item. Check for a custom or newer template before assigning a type.",
    ),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guide {
    pub label: &'static str,
    pub action: &'static str,
}

pub const PASSKEY_ACTION: &str = "Desktop 1PUX cannot establish passkey access. Use Credential Exchange on supported iOS or Android apps, or register a new passkey at each site. Test sign-in before removing the original. DeepHatch cannot sign in with passkeys.";
pub const OTP_ACTION: &str = "Keep your authenticator. Verify a fresh time-based code at the service. Never copy seeds into visible fields. Counter-based HOTP is unsupported. Keep the original counter synchronized with the service or re-enroll.";
pub const HOTP_ACTION: &str = "Counter-based HOTP is unsupported. Keep the original authenticator. Preserve the authoritative counter and verify safe synchronization with the service before switching, or re-enroll at the service. Never guess or advance a counter to test it.";
pub const RECOVERY_ACTION: &str = "Check recovery codes separately, including hidden or free-text fields. Keep a secure backup until replacement codes are verified.";

/// Show these even if there are no findings. Missing markers do not prove absence.
pub const REVIEW_GUIDES: [Guide; 6] = [
    Guide {
        label: "One-time passwords",
        action: OTP_ACTION,
    },
    Guide {
        label: "Passkeys",
        action: PASSKEY_ACTION,
    },
    Guide {
        label: "Attachments",
        action: "Verify each file and its item association. A matching name alone does not prove transfer.",
    },
    Guide {
        label: "Recovery codes",
        action: RECOVERY_ACTION,
    },
    Guide {
        label: "SSH keys",
        action: "Verify the fingerprint and test access separately. A key marker does not prove signing works.",
    },
    Guide {
        label: "Password history",
        action: "Keep the original history protected. Previous passwords are excluded from current credentials.",
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PasskeyEvidence {
    /// Desktop exports can omit passkeys entirely.
    NotEstablished,
    /// A field name was observed. No private material, transfer or authentication was verified.
    MarkerOnly,
}
