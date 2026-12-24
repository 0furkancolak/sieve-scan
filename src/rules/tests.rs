use super::*;

/// Fake secrets are joined at run time, so none of them appears in the source.
fn first_match(text: &str) -> Option<String> {
    let rules = compile().unwrap();
    rules.iter().find(|rule| rule.secrets_in(text.as_bytes()).next().is_some()).map(|rule| rule.id.clone())
}

fn assert_rule(expected: &str, parts: &[&str]) {
    assert_eq!(first_match(&parts.concat()), Some(expected.to_owned()), "{parts:?}");
}

fn assert_clean(text: &str) {
    assert_eq!(first_match(text), None, "{text}");
}

#[test]
fn every_rule_captures_the_secret_and_has_a_unique_id() {
    let rules = compile().unwrap();
    for rule in &rules {
        assert_eq!(rule.regex.captures_len(), 2, "{}", rule.id);
        assert_eq!(ids().filter(|id| rule.id == *id).count(), 1, "{}", rule.id);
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
        "if password == \"",
        "if password !== \"",
        "SMTP_PASS=\"",
        "dbPass = \"",
        "pass: \"",
    ] {
        assert_rule("quoted-assignment", &[start, fake, "\""]);
    }
}

#[test]
fn recognizes_unquoted_assignments() {
    assert_rule("unquoted-assignment", &["DB_PASSWORD=", "notreal123"]);
    assert_rule("unquoted-assignment", &["DB_PASS=", "notreal123X"]);
    assert_rule("unquoted-assignment", &["ENCRYPTION_KEY=", &"0123456789abcdef".repeat(4)]);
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

#[test]
fn recognizes_tokens_after_an_underscore() {
    let fake40 = "FAKE0".repeat(8);
    assert_rule("github-token", &["MY_gh", "p_", &fake40]);
    assert_rule("aws-access-key-id", &["KEY_AK", "IA", "FAKEFAKEFAKEFAKE", "_OLD"]);
    assert_clean(&["high", "p_", &fake40].concat());
}

#[test]
fn a_dollar_sign_in_single_quotes_can_start_a_password() {
    assert_rule("quoted-assignment", &["password='$", "ecretNotReal123'"]);
    assert_clean("password='$DB_PASSWORD_1'");
    assert_clean("password=\"$dbPassword1\"");
    assert_clean(r#"{\"password\": \"$dbPassword1\"}"#);
}

#[test]
fn recognizes_command_arguments() {
    for start in ["--password ", "--db-password '", "--api-key  ", "--pass "] {
        assert_rule("command-argument", &["tool ", start, "notreal123X"]);
    }
    for text in [
        "tool --password $DB_PASSWORD_1",
        "tool --password <password-1>",
        "tool --password --port=54321",
        "tool --password-file secrets-1234",
        "tool --token /run/secrets/token1",
        "tool --bypass section-1234",
        "use --password to authenticate",
    ] {
        assert_clean(text);
    }
}

#[test]
fn recognizes_xml_elements() {
    for (open, close) in [("<password>", "</password>"), ("<db.pass id=\"1\">", "</db.pass>")] {
        assert_rule("xml-element", &[open, "notreal123X", close]);
    }
    assert_clean("<password>${db.password1}</password>");
    assert_clean("<password>required</password>");
    assert_clean("<passenger>number-1234</passenger>");
}

#[test]
fn recognizes_authorization_headers() {
    for start in ["Authorization: Bearer ", "\"Authorization\", \"Bearer ", "authorization: 'Basic "] {
        assert_rule("authorization-header", &[start, "notreal123X"]);
    }
    assert_clean("Authorization: Bearer <token-1234>");
    assert_clean("Authorization: Bearer $API_TOKEN_1");
    assert_clean("Authorization: Bearer your-token-here");
}

#[test]
fn names_that_only_contain_pass_are_not_secret() {
    for text in [
        "bypass = \"section-1234\"",
        "passenger = \"number-1234\"",
        "compass: \"heading-1234\"",
        "PASS: login_test_1234",
        "if token == expected_value1 {",
        "foreign_key = \"user_id_1234\"",
    ] {
        assert_clean(text);
    }
}

#[test]
fn letters_of_every_alphabet_count_as_plain_words() {
    for word in [
        "Şifreniz",
        "çözüm",
        "güçlü_şifre",
        "Парольный",
        "密码不能为空请重新输入",
        // Decomposed letters: a base letter followed by a combining mark.
        "s\u{327}ifreniz_go\u{308}ster",
    ] {
        assert_clean(&format!("password: {word}"));
        assert_clean(&format!("password = \"{word}\""));
        assert_clean(&format!("<password>{word}</password>"));
        assert_clean(&format!("tool --password {word}"));
    }
}

#[test]
fn length_is_counted_in_characters() {
    assert_clean("password = \"şğüçö1!\"");
    assert_rule("quoted-assignment", &["password = \"", "şğüçöı1!", "\""]);
}

#[test]
fn mixed_values_with_other_alphabets_are_still_reported() {
    for value in ["Gizli_Şifre9!", "çokgizli42", "Пароль123!", "密码不是真的的123!"] {
        assert_rule("quoted-assignment", &["password = \"", value, "\""]);
        assert_rule("unquoted-assignment", &["password: ", value]);
    }
}

#[test]
fn rust_types_are_not_values() {
    for text in [
        "let private_key: Pkcs8V1Der = load();",
        "let private_key: Pkcs8V1Der=load();",
        "token: base64::Encoded",
        "let secret = sha2::digest::Output",
    ] {
        assert_clean(text);
    }
    assert_rule("unquoted-assignment", &["token: ", "Pkcs8V1Der"]);
    assert_rule("unquoted-assignment", &["token: ", "abc::12/xyz"]);
    assert_rule("unquoted-assignment", &["token=", "notreal123=="]);
}

#[test]
fn file_paths_with_placeholders_are_not_values() {
    for path in ["{files}/pebble-key.pem", "/etc/{host}/key-{id}.pem", "{}/key1.pem"] {
        assert_clean(&format!("\"private_key\": \"{path}\""));
    }
    for value in ["{files}pebble1", "a{b/c1d2e3", "{a}/b$c1d2!", "/etc/x1/y2=z"] {
        assert_rule("quoted-assignment", &["password = \"", value, "\""]);
    }
}

#[test]
fn recognizes_assignments_in_other_languages() {
    let fake = "notreal123X";
    for (start, end) in [
        ("os.environ[\"DB_PASSWORD\"] = \"", "\""),
        ("config['password'] = '", "'"),
        ("ENV['API_KEY'] ||= '", "'"),
        ("SECRET_KEY = b\"", "\""),
        ("SECRET_KEY = r'", "'"),
        ("SECRET_KEY = f\"", "\""),
        ("let secret = br#\"", "\"#;"),
        ("var password string = \"", "\""),
    ] {
        assert_rule("quoted-assignment", &[start, fake, end]);
    }
}

#[test]
fn braces_are_ordinary_characters_outside_formatted_strings() {
    assert_rule("quoted-assignment", &["pwdf:\"", "not{real123", "\""]);
    assert_rule("quoted-assignment", &["pwd = b\"", "not{real123", "\""]);
    assert_clean("pwd = f\"not{real123\"");
    assert_clean(r#"pwd = f\"not{real123\""#);
}

#[test]
fn recognizes_php_constants() {
    for (start, end) in [("define('DB_PASSWORD', '", "');"), ("define(\"DB_PASS\", \"", "\");")] {
        assert_rule("php-define", &[start, "notreal123X", end]);
    }
}

#[test]
fn ignores_lookups_and_interpolation_in_other_languages() {
    for text in [
        "value = os.environ[\"DB_PASSWORD_1\"]",
        "config['password'] = os.getenv('DB_PASSWORD_1')",
        "config['password'] = config['old_password_1']",
        "SECRET_KEY = f\"{prefix}-key-{number1}\"",
        "SECRET_KEY = rf'{prefix1}_key'",
        "var password string = os.Getenv(\"DB_PASSWORD_1\")",
        "define('DB_PASSWORD', getenv('DB_PASSWORD_1'));",
        "define('LANGUAGE', 'english-1234');",
    ] {
        assert_clean(text);
    }
}

#[test]
fn recognizes_passwords_in_connection_strings() {
    let fake = "notreal123X";
    for (start, end) in [
        ("\"Server=x;Password=", "\""),
        ("\"Server=x;User Id=app;Pwd=", ";Database=y\""),
        ("'Password=", ";Server=x'"),
        ("\"host=x user=app password=", "\""),
    ] {
        assert_rule("connection-string", &[start, fake, end]);
    }
    for text in [
        "\"Server=x;Password={0}\"",
        "\"Server=x;Password={password_1}\"",
        r#"\"Server=x;Password={password_1}\""#,
        "\"Server=x;Password=${DB_PASSWORD_1};\"",
        "\"Server=x;Password=\" + password1 + \";\"",
        "\"Server=x;Password=your-password;\"",
        "a=\"x\";password=loadPassword1();",
    ] {
        assert_clean(text);
    }
}

#[test]
fn names_that_describe_a_secret_are_not_secret() {
    for text in [
        "token_count = 1234567890",
        "maxTokenLimit: 1234567890",
        "tokenizer: \"gpt2-medium\"",
        "secret_name: my-app-secret-v2",
        "\"secretName\": \"my-app-secret-v2\"",
        "<secretName>my-app-secret-v2</secretName>",
        "password_length = \"at-least-12\"",
    ] {
        assert_clean(text);
    }
    assert_rule("unquoted-assignment", &["token = ", "1234567890"]);
    assert_rule("unquoted-assignment", &["tokenizer_api_key = ", "notreal123X"]);
    assert_rule("quoted-assignment", &["secret_name_key = \"", "notreal123X", "\""]);
    assert_rule("github-token", &["secret_name = gh", "p_", &"FAKE0".repeat(8)]);
}
