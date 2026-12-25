//! Values that reach a secret name through a function call.

use super::{Definition, Evidence, Origin};
use crate::severity::Severity;

const REVOKE: &str = "Change this password or key where it is used.";

/// Functions that only convert a literal. Any other function could just as well look
/// the value up, as in `password = read("db-password-1")`.
macro_rules! conversion {
    () => {
        concat!(
            r"(?-i:(?:new\s+)?(?:String::from|SecretString::(?:from|new)|SecretBox::new|Secret::new",
            r"|Zeroizing::new|Cow::(?:from|Borrowed)|(?:Box|Rc|Arc)::from|CString::new|Bytes::from(?:_static)?",
            r"|Some|Ok|Just|String|NSString|std::string|\[\]byte|\[\]rune|bytes|str|SecretStr|Buffer\.from)\s*\(\s*)"
        )
    };
}

pub const FUNCTIONS: &[Definition] = &[
    Definition {
        id: "converted-assignment",
        severity: Severity::Medium,
        title: "A password or key that is converted before it is assigned, as in `String::from(\"...\")`",
        revoke: REVOKE,
        origin: Origin::Later,
        evidence: Evidence::Assigned,
        pattern: concat!(
            r"(?i)(?:",
            keyword!(),
            r"[\w-]*|",
            abbreviated_password!(),
            r"|\bpass\b)",
            r#"\\?["']?\]?"#,
            // Unlike in a plain assignment, the type may have parameters.
            r"(?:\s*:\s*[\w:<>&' ]{1,60}=\s*|",
            assignment_operator!(),
            r")",
            conversion!(),
            r##"{1,2}(?:[bfru]{1,2}#{0,3})?["'`]([^\s"'`]{8,})["'`]"##,
        ),
    },
    Definition {
        id: "named-argument",
        severity: Severity::Medium,
        title: "A password or key passed to a function after its name, as in `setenv(\"PASSWORD\", \"...\")`",
        revoke: REVOKE,
        origin: Origin::Later,
        evidence: Evidence::Assigned,
        pattern: concat!(
            r#"(?i)\(\s*["'`](?:[\w./-]*"#,
            keyword!(),
            r"[\w-]*|[\w./-]*",
            abbreviated_password!(),
            r#"|pass)(?:["'`]\s*,\s*(?:"#,
            conversion!(),
            // In `putenv("PASSWORD=...")` name and value share one literal.
            r##"{1,2})?(?:[bfru]{1,2}#{0,3})?["'`]|=)([^\s"'`]{8,})["'`]"##,
        ),
    },
    Definition {
        id: "secret-setter",
        severity: Severity::Medium,
        title: "A password or key passed to a function named after it, as in `set_password(\"...\")`",
        revoke: REVOKE,
        origin: Origin::Later,
        evidence: Evidence::Received,
        pattern: concat!(
            // A plain `pass` is left out, because test tools use it for messages.
            r"(?i)\b\w*(?:",
            keyword!(),
            r"|",
            abbreviated_password!(),
            r")\s*\(\s*",
            conversion!(),
            r##"{0,2}(?:[bfru]{1,2}#{0,3})?["'`]([^\s"'`]{8,})["'`]#{0,3}[\s)]*"##,
            // With a second text, the first one is usually an account or a service.
            r#"(?:\)|,(?:\s*[^\s"'`]|[ \t]*(?:[\r\n]|$)))"#,
        ),
    },
];
