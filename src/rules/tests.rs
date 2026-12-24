use super::*;

/// Fake secrets are joined at run time, so none of them appears in the source.
fn first_match(text: &str) -> Option<&'static str> {
    compile().unwrap().into_iter().find_map(|rule| {
        let captures = rule.regex.captures(text.as_bytes())?;
        let accepted = rule.accepts(captures.get(1)?.as_bytes());
        accepted.then_some(rule.id)
    })
}

fn assert_rule(expected: &str, parts: &[&str]) {
    assert_eq!(first_match(&parts.concat()), Some(expected), "{parts:?}");
}

fn assert_clean(text: &str) {
    assert_eq!(first_match(text), None, "{text}");
}

#[test]
fn every_rule_captures_the_secret_and_has_a_unique_id() {
    let rules = compile().unwrap();
    for rule in &rules {
        assert_eq!(rule.regex.captures_len(), 2, "{}", rule.id);
        assert_eq!(ids().filter(|id| *id == rule.id).count(), 1, "{}", rule.id);
    }
}

#[test]
fn recognizes_private_keys() {
    for kind in ["", "RSA ", "OPENSSH ", "ENCRYPTED "] {
        assert_rule("private-key", &["-----BEGIN ", kind, "PRIVATE", " KEY-----"]);
    }
    assert_rule("private-key", &["-----BEGIN PGP PRIVATE", " KEY BLOCK-----"]);
    assert_clean("-----BEGIN PUBLIC KEY-----");
}

#[test]
fn recognizes_service_tokens() {
    let fake20 = "FAKE0".repeat(4);
    let fake40 = "FAKE0".repeat(8);
    let fake35 = "FAKE0".repeat(7);
    let fake48 = "FAKE".repeat(12);
    let fake36 = "FAKE".repeat(9);
    let telegram = "A".repeat(33);
    let github_fine = "FAKE0".repeat(13);
    let samples: [(&str, &[&str]); 16] = [
        ("aws-access-key-id", &["AK", "IA", "FAKEFAKEFAKEFAKE"]),
        ("aws-secret-access-key", &["AWS_SECRET_ACCESS_KEY", "=", &fake40]),
        ("github-token", &["gh", "p_", &fake40]),
        ("github-token", &["github", "_pat_", &github_fine]),
        ("gitlab-token", &["gl", "pat-", &fake20]),
        ("slack-token", &["xo", "xb-", &fake20]),
        ("slack-webhook", &["https://hooks.slack", ".com/services/", "T0/B0/", &fake20]),
        ("stripe-key", &["sk", "_live_", &fake20]),
        ("google-api-key", &["AI", "za", &fake35]),
        ("anthropic-api-key", &["sk-", "ant-", &fake20]),
        ("openai-api-key", &["sk-", "proj-", &fake20]),
        ("openai-api-key", &["sk", "-", &fake48]),
        ("npm-token", &["np", "m_", &fake36]),
        ("telegram-bot-token", &["12345678", ":AA", &telegram]),
        ("jwt", &["ey", "J", &fake20, ".ey", "J", &fake20, ".", &fake20]),
        ("url-password", &["postgres://app:", "fake", "@localhost/db"]),
    ];
    for (rule, parts) in samples {
        assert_rule(rule, parts);
    }
}

#[test]
fn recognizes_quoted_assignments() {
    let fake = "not-real-123";
    for start in [
        "password = \"",
        "const DB_PASSWORD: &str = \"",
        "{\"apiKey\": \"",
        "{\\\"token\\\": \\\"",
        "secret := \"",
        "'client_secret' => \"",
    ] {
        assert_rule("quoted-assignment", &[start, fake, "\""]);
    }
}

#[test]
fn recognizes_unquoted_assignments() {
    assert_rule("unquoted-assignment", &["DB_PASSWORD=", "notreal123"]);
    assert_rule("unquoted-assignment", &["  api_key: ", "notreal123", "  # note"]);
}

#[test]
fn ignores_references_and_plain_words() {
    for text in [
        r#"password = "${DB_PASSWORD1}""#,
        r#"password = "{{ vault.password1 }}""#,
        r#"password: "<your-password-1>""#,
        r#"token_type = "access_token""#,
        r#"password = "********""#,
        "PASSWORD=$DB_PASSWORD_1",
        "PASSWORD=%DB_PASSWORD_1%",
        "PASSWORD=$(pass-show-db1)",
        "let token = parse_token2(input);",
        "if token == expected_value1 {",
        "password: config.password1",
        "postgres://app:${PASSWORD}@localhost/db",
        "https://example.com:8080/@user",
    ] {
        assert_clean(text);
    }
}

#[test]
fn recognizes_random_text_without_a_keyword() {
    let random = ["q7Zp2LxV9mKc", "4RtB8wNd1YhS", "6gJf3XaE5uQo"];
    assert_rule("high-entropy", &random);
}

#[test]
fn ignores_hashes_identifiers_and_long_blobs() {
    assert_clean(&"0123456789abcdef".repeat(4));
    let hash = "0123456789abcdef".repeat(2);
    assert_clean(&format!("https://example.com/User/Project-X/blob/{hash}/src/lib"));
    assert_clean("this_is_a_very_long_function_name_in_the_code");
    let random = ["q7Zp2LxV9mKc", "4RtB8wNd1YhS", "6gJf3XaE5uQo"].concat();
    assert_clean(&format!("integrity: sha512-{random}=="));
    assert_clean(&random.repeat(6));
}
