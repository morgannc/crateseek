use crate::AppError;

const MAX_REASON_LEN: usize = 64;

pub(crate) fn sanitize_reason(reason: &str) -> String {
    reason
        .trim()
        .chars()
        .filter(|ch| ch.is_ascii_graphic() || *ch == ' ')
        .take(MAX_REASON_LEN)
        .collect()
}

pub(crate) fn map_login_rejected(reason: &str, _detail: Option<&str>) -> AppError {
    let cleaned = sanitize_reason(reason);
    let code = match cleaned.to_ascii_uppercase().as_str() {
        "INVALIDUSERNAME" => "LOGIN_INVALID_USERNAME",
        "EMPTYPASSWORD" => "LOGIN_EMPTY_PASSWORD",
        "INVALIDPASS" => "LOGIN_INVALID_PASS",
        "INVALIDVERSION" => "LOGIN_INVALID_VERSION",
        "SVRFULL" => "LOGIN_SERVER_FULL",
        "SVRPRIVATE" => "LOGIN_SERVER_PRIVATE",
        _ => "LOGIN_REJECTED",
    };
    let message = match code {
        "LOGIN_REJECTED" if !cleaned.is_empty() => {
            format!("login rejected: {}", cleaned)
        }
        "LOGIN_REJECTED" => "login rejected".to_owned(),
        _ => format!("login rejected: {}", cleaned.to_ascii_uppercase()),
    };
    AppError::new(code, message)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(reason: &str) -> String {
        map_login_rejected(reason, None).code
    }

    #[test]
    fn maps_all_known_reasons() {
        assert_eq!(code("INVALIDUSERNAME"), "LOGIN_INVALID_USERNAME");
        assert_eq!(code("EMPTYPASSWORD"), "LOGIN_EMPTY_PASSWORD");
        assert_eq!(code("INVALIDPASS"), "LOGIN_INVALID_PASS");
        assert_eq!(code("INVALIDVERSION"), "LOGIN_INVALID_VERSION");
        assert_eq!(code("SVRFULL"), "LOGIN_SERVER_FULL");
        assert_eq!(code("SVRPRIVATE"), "LOGIN_SERVER_PRIVATE");
    }

    #[test]
    fn matches_reason_case_insensitively_and_trimmed() {
        assert_eq!(code("  invalidpass  "), "LOGIN_INVALID_PASS");
        assert_eq!(code("SvrFull\n"), "LOGIN_SERVER_FULL");
        assert_eq!(code("emptyPassword"), "LOGIN_EMPTY_PASSWORD");
    }

    #[test]
    fn falls_back_for_unknown_or_empty_reason() {
        let unknown = map_login_rejected(" ACCESSDENIED ", None);
        assert_eq!(unknown.code, "LOGIN_REJECTED");
        assert_eq!(unknown.message, "login rejected: ACCESSDENIED");

        let empty = map_login_rejected("   ", None);
        assert_eq!(empty.code, "LOGIN_REJECTED");
        assert_eq!(empty.message, "login rejected");
    }

    #[test]
    fn keeps_unknown_reason_safe_and_ignores_detail() {
        let mapped = map_login_rejected(
            " BAD\nREASON\twith-secret-password ",
            Some("detail with alice and hunter2"),
        );
        assert_eq!(mapped.code, "LOGIN_REJECTED");
        assert!(!mapped.message.contains('\n'));
        assert!(!mapped.message.contains('\t'));
        assert!(!mapped.message.contains("hunter2"));
        assert!(!mapped.message.contains("alice"));

        let long = map_login_rejected(&"A".repeat(200), None);
        assert_eq!(long.code, "LOGIN_REJECTED");
        assert_eq!(
            long.message,
            format!("login rejected: {}", "A".repeat(MAX_REASON_LEN))
        );

        let known = map_login_rejected("INVALIDPASS", Some("hunter2"));
        assert_eq!(known.code, "LOGIN_INVALID_PASS");
        assert!(!known.message.contains("hunter2"));
    }
}
