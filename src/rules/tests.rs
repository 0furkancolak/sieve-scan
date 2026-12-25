use super::*;

/// Fake secrets are joined at run time, so none of them appears in the source.
fn first_match(text: &str) -> Option<String> {
    let rules = compile().unwrap();
    let is_match = |rule: &&Rule| {
        let found = text.lines().any(|line| rule.secrets_in(line.as_bytes()).next().is_some());
        // The search of the whole text must never rule out a line that matches.
        assert!(!found || rule.may_match(text.as_bytes()), "{}", rule.id);
        found
    };
    rules.iter().find(is_match).map(|rule| rule.id.clone())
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

/// Repeats a pattern of hexadecimal digits up to the given length.
fn hex(length: usize) -> String {
    "fake0123456789ab".replace('k', "c").chars().cycle().take(length).collect()
}

fn upper(length: usize) -> String {
    "FAKE234567".chars().cycle().take(length).collect()
}

fn mixed(length: usize) -> String {
    ["q7Zp2LxV9mKc4RtB8wNd1YhS", "6gJf3XaE5uQoHiTkMyUb", "CsDrGvPeWzAnFjOl"]
        .concat()
        .chars()
        .collect::<Vec<_>>()
        .into_iter()
        .cycle()
        .take(length)
        .collect()
}

/// The first part of each token is split, so that no token appears in the source.
fn service_samples() -> Vec<(&'static str, Vec<String>)> {
    let sample = |parts: &[&str]| parts.iter().map(|part| (*part).to_owned()).collect::<Vec<_>>();
    vec![
        ("putty-private-key", sample(&["PuTTY-User-", "Key-File-3: ", "ssh-ed25519"])),
        ("ssh2-private-key", sample(&["---- BEGIN SSH2 ", "ENCRYPTED PRIVATE KEY ----"])),
        ("age-secret-key", sample(&["AGE-SECRET", "-KEY-1", &"QPZRY".repeat(12)[..58]])),
        ("jwk-private-key", sample(&["{\"kty\": \"EC\", \"d\"", ": \"", &mixed(43), "\"}"])),
        ("aws-bedrock-key", sample(&["AB", "SK", &mixed(110)])),
        ("azure-client-secret", sample(&["\"abc8", "Q~", &mixed(34), "\""])),
        ("azure-storage-key", sample(&["AccountName=x;Account", "Key=", &mixed(86), "=="])),
        ("azure-sas-signature", sample(&["https://x.example/?se=1&s", "ig=", &mixed(43), "%3D"])),
        ("google-oauth-secret", sample(&["GOC", "SPX-", &mixed(28)])),
        ("google-oauth-token", sample(&["ya", "29.", &mixed(40)])),
        ("digitalocean-token", sample(&["dop", "_v1_", &hex(64)])),
        ("heroku-api-key", sample(&["HRKU", "-AA", &mixed(58)])),
        ("cloudflare-origin-key", sample(&["v1", ".0-", &hex(24), "-", &hex(146)])),
        ("fly-token", sample(&["fo", "1_", &mixed(43)])),
        ("netlify-token", sample(&["nf", "p_", &mixed(36)])),
        ("vault-token", sample(&["hv", "s.", &mixed(24)])),
        ("terraform-cloud-token", sample(&[&mixed(14), ".atlas", "v1.", &mixed(60)])),
        ("pulumi-token", sample(&["pu", "l-", &hex(40)])),
        ("doppler-token", sample(&["dp.", "pt.", &mixed(43)])),
        ("onepassword-token", sample(&["ops_", "eyJ", &mixed(250)])),
        ("databricks-token", sample(&["da", "pi", &hex(32)])),
        ("supabase-key", sample(&["sb_", "secret_", &mixed(24)])),
        ("planetscale-token", sample(&["pscale", "_tkn_", &mixed(43)])),
        ("stripe-webhook-secret", sample(&["wh", "sec_", &mixed(32)])),
        ("square-token", sample(&["sq0", "atp-", &mixed(22)])),
        ("braintree-token", sample(&["access_token", "$sandbox$", &hex(16), "$", &hex(32)])),
        ("shopify-token", sample(&["shp", "at_", &hex(32)])),
        ("flutterwave-key", sample(&["FLW", "SECK-", &hex(32), "-X"])),
        ("slack-app-token", sample(&["xa", "pp-1-A0FAKE-123-", &hex(64)])),
        ("discord-bot-token", sample(&["M", &mixed(23), ".", "Gfake0", ".", &mixed(38)])),
        ("discord-webhook", sample(&["discord.com/api", "/webhooks/", "123456789012345678/", &mixed(68)])),
        (
            "teams-webhook",
            sample(&[
                "x.webhook.office.com",
                "/webhookb2/",
                &format!("{0}@{0}/IncomingWebhook/{1}/{0}", hex(36), hex(32)),
            ]),
        ),
        ("sendgrid-key", sample(&["S", "G.", &mixed(22), ".", &mixed(43)])),
        ("mailgun-key", sample(&["ke", "y-", &hex(32)])),
        ("mailchimp-key", sample(&[&hex(32), "-us", "12"])),
        ("brevo-key", sample(&["xkey", "sib-", &hex(64), "-", &mixed(16)])),
        ("resend-key", sample(&["r", "e_", &mixed(8), "_", &mixed(24)])),
        ("pypi-token", sample(&["pypi-", "AgEIcHlwaS5vcmc", &mixed(60)])),
        ("rubygems-key", sample(&["ruby", "gems_", &hex(48)])),
        ("crates-io-token", sample(&["ci", "o", &mixed(32)])),
        ("nuget-key", sample(&["oy", "2", &hex(43)])),
        ("clojars-token", sample(&["CLO", "JARS_", &hex(60)])),
        ("docker-token", sample(&["dckr", "_pat_", &mixed(27)])),
        ("artifactory-key", sample(&["AK", "Cp", &mixed(69)])),
        ("gitlab-other-token", sample(&["gl", "rt-", &mixed(20)])),
        ("atlassian-token", sample(&["ATA", "TT3", &mixed(180)])),
        ("linear-key", sample(&["lin", "_api_", &mixed(40)])),
        ("notion-token", sample(&["nt", "n_", &mixed(46)])),
        ("figma-token", sample(&["fi", "gd_", &mixed(40)])),
        ("airtable-token", sample(&["pa", "t", &mixed(14), ".", &hex(64)])),
        ("postman-key", sample(&["PM", "AK-", &hex(24), "-", &hex(34)])),
        ("sentry-token", sample(&["snt", "ryu_", &hex(64)])),
        ("grafana-token", sample(&["gl", "sa_", &mixed(32), "_", &hex(8)])),
        ("new-relic-key", sample(&["NR", "AK-", &upper(27)])),
        ("dynatrace-token", sample(&["dt0", "c01.", &upper(24), ".", &upper(64)])),
        ("hugging-face-token", sample(&["h", "f_", &mixed(34)])),
        ("replicate-token", sample(&["r", "8_", &mixed(37)])),
        ("groq-key", sample(&["gs", "k_", &mixed(52)])),
        ("openrouter-key", sample(&["sk-", "or-v1-", &hex(64)])),
        ("perplexity-key", sample(&["pp", "lx-", &mixed(48)])),
        ("url-parameter", sample(&["https://x.example/?a=1&", "api_key=", "notreal123X", "&b=2"])),
    ]
}

#[test]
fn every_service_rule_recognizes_its_format() {
    let samples = service_samples();
    for definition in services::SERVICES {
        let sample = samples.iter().find(|(id, _)| *id == definition.id);
        let (_, parts) = sample.unwrap_or_else(|| panic!("no sample for {}", definition.id));
        let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
        assert_rule(definition.id, &parts);
        // Also inside other text, and on a later line of a file.
        assert_rule(definition.id, &["first\n\t\"", &parts.concat(), "\" # note"]);
    }
}

#[test]
fn text_that_resembles_a_service_format_is_not_reported() {
    for text in [
        "discord.com/api/webhooks/123/short".to_owned(),
        "MyLongClassNameForTesting.method.anotherLongMethodNameInTheClass".to_owned(),
        format!("cio{}", "a".repeat(32)),
        format!("oy2{}", hex(60)),
        format!("monkey-{}", hex(32)),
        "https://x.example/?token=${API_TOKEN_1}&a=1".to_owned(),
        "https://x.example/?token=your-token-here".to_owned(),
        "\"kty\": \"EC\", \"d\": \"short\"".to_owned(),
    ] {
        assert_clean(&text);
    }
}

#[test]
fn recognizes_values_passed_after_a_secret_name() {
    let fake = "notreal123X";
    for (start, end) in [
        ("setenv(\"PASSWORD\", \"", "\", 1);"),
        ("os.Setenv(\"DB_PASSWORD\", \"", "\")"),
        ("System.setProperty(\"db.password\", \"", "\");"),
        ("command.env(\"DB_PASS\", \"", "\")"),
        ("map.insert( 'api_key' , '", "' )"),
        ("headers.set(\"X-Api-Key\", \"", "\")"),
        ("map.insert(\"token\", String::from(\"", "\"))"),
        ("putenv(\"DB_PASSWORD=", "\")"),
    ] {
        assert_rule("named-argument", &[start, fake, end]);
    }
    for text in [
        "setenv(\"PASSWORD\", password1, 1)",
        "getenv(\"TOKEN\", \"\")",
        "setenv(\"PASSWORD\", \"${DB_PASSWORD_1}\")",
        "add(\"password\", \"your-password\")",
        "add(\"token_type\", \"access-token-2\")",
        "add(\"user\", \"number-1234\")",
        "add(\"password\", lookup(\"db-password-1\"))",
        "add(\"password\", \"Enter password 1 here\")",
    ] {
        assert_clean(text);
    }
}

#[test]
fn recognizes_converted_literals() {
    let fake = "notreal123X";
    for (start, end) in [
        ("let password = String::from(\"", "\");"),
        ("let password: Option<String> = Some(\"", "\".into());"),
        ("let api_key = Some(String::from(\"", "\"));"),
        ("password := []byte(\"", "\")"),
        ("String password = new String(\"", "\");"),
        ("secret_key: SecretString::from(\"", "\"),"),
        ("client_secret = Buffer.from('", "')"),
    ] {
        assert_rule("converted-assignment", &[start, fake, end]);
    }
    for text in [
        "let password = String::from(\"your-password\");",
        "let password = read(\"db-password-1\");",
        "let token = input(\"Token-2:\")",
        "token_name = String::from(\"access-token-2\")",
        "let password = String::from(password1);",
        "password := []byte(\"${DB_PASSWORD_1}\")",
    ] {
        assert_clean(text);
    }
}

#[test]
fn recognizes_values_passed_to_a_function_named_after_a_secret() {
    let fake = "notreal123X";
    for (start, end) in [
        ("user.set_password(\"", "\")"),
        ("Client::new().with_api_key(\"", "\")"),
        ("options.setClientSecret('", "');"),
        ("builder.password(\"", "\")"),
        ("Password(\"", "\")"),
        ("config.set_db_pass( \"", "\" )"),
        ("check_password(\"", "\", user.hash)"),
        ("hash_password(b\"", "\")"),
        (".password(String::from(\"", "\"))"),
        ("set_password(\"", "\","),
    ] {
        assert_rule("secret-setter", &[start, fake, end]);
    }
}

#[test]
fn functions_that_take_a_name_or_a_message_do_not_receive_a_secret() {
    for text in [
        "get_password(\"db-main-1\")",
        "vault.readSecret(\"kv/app-1\")",
        "client.tryGetAccessToken(\"service-1\")",
        "HTTPGetToken(\"service-1\")",
        "create_secret(\"db-main-1\")",
        "rawToken(\"0e+12456789\")",
        "t.pass(\"tests/run-1/*.rs\")",
        "bypass(\"section-1234\")",
        "user.set_password(\"your-password\")",
        "user.set_password(\"${DB_PASSWORD_1}\")",
        "user.set_password(password1)",
        "user.set_password(\"prefix-1\" + suffix)",
        "set_password_length(\"at-least-12\")",
        // The first of several texts is usually an account or a service.
        "keyring.set_password(\"service-1\", \"user\", password)",
    ] {
        assert_clean(text);
    }
}
