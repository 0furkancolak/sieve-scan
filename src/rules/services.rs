//! Credentials with a format that only one service or program uses.
//!
//! Some patterns are adapted from Gitleaks, whose licence is in `THIRD_PARTY_LICENSES.txt`.

use super::{Definition, Evidence, Origin};
use crate::severity::Severity::{self, Critical, High, Medium};

/// Any text around the token may touch it, except letters and digits.
macro_rules! token {
    ($pattern:expr) => {
        concat!(r"(?:\b|_)(", $pattern, r")")
    };
}

/// The format has a fixed length, so longer text is something else.
macro_rules! exact_token {
    ($pattern:expr) => {
        concat!(r"(?:\b|_)(", $pattern, r")(?:\b|_)")
    };
}

const fn service(
    id: &'static str,
    severity: Severity,
    title: &'static str,
    revoke: &'static str,
    pattern: &'static str,
) -> Definition {
    Definition { id, severity, title, revoke, origin: Origin::Later, evidence: Evidence::Format, pattern }
}

const fn random_token(definition: Definition) -> Definition {
    Definition { evidence: Evidence::Random, ..definition }
}

const fn literal(definition: Definition) -> Definition {
    Definition { evidence: Evidence::Literal, ..definition }
}

pub const SERVICES: &[Definition] = &[
    // Private keys that do not use the PEM header.
    service(
        "putty-private-key",
        Critical,
        "A private key of PuTTY",
        "Replace the key pair, and remove the public key from `authorized_keys` on every server.",
        r"(PuTTY-User-Key-File-[23]: [a-z0-9-]{3,40})",
    ),
    service(
        "ssh2-private-key",
        Critical,
        "A private key in the format of ssh.com",
        "Replace the key pair, and remove the public key from every server.",
        r"(---- BEGIN SSH2 ENCRYPTED PRIVATE[ ]KEY ----)",
    ),
    service(
        "age-secret-key",
        Critical,
        "A private key of the age encryption tool",
        "Create a new key with `age-keygen` and encrypt the files again. Old copies stay readable with the old key.",
        exact_token!(r"AGE-SECRET-KEY-1[QPZRY9X8GF2TVDW0S3JN54KHCE6MUA7L]{58}"),
    ),
    service(
        "jwk-private-key",
        Critical,
        "The private part of a JSON Web Key",
        "Remove the key from the key set that your service publishes and sign with a new one.",
        r#""kty"\s*:[^{}]*"d"\s*:\s*"([A-Za-z0-9_-]{43,})""#,
    ),
    // Cloud platforms.
    service(
        "aws-bedrock-key",
        High,
        "An Amazon Bedrock API key",
        "AWS console: IAM > Users > Security credentials > API keys for Amazon Bedrock.",
        token!(r"ABSK[A-Za-z0-9+/]{109,}={0,2}"),
    ),
    service(
        "azure-client-secret",
        Critical,
        "A client secret of an app in Microsoft Entra ID",
        "Azure portal: Microsoft Entra ID > App registrations > your app > Certificates & secrets.",
        r"(?:^|[^A-Za-z0-9_~.-])([A-Za-z0-9_~.]{3}[0-9]Q~[A-Za-z0-9_~.-]{31,34})(?:[^A-Za-z0-9_~.-]|$)",
    ),
    service(
        "azure-storage-key",
        Critical,
        "A key of an Azure storage account or a similar service",
        "Azure portal: Storage account > Access keys > Rotate key.",
        r"(?i)(?:Account|SharedAccess)Key=([a-z0-9/+]{43}=|[a-z0-9/+]{86}==)",
    ),
    service(
        "azure-sas-signature",
        High,
        "The signature of an Azure shared access link. It works until it expires",
        "Rotate the storage account key, or remove the access policy, that signed the link.",
        r"[?&;]sig=([A-Za-z0-9%/+]{43,}(?:%3[Dd]|=))",
    ),
    service(
        "google-oauth-secret",
        High,
        "A Google OAuth client secret",
        "Google Cloud console: APIs & Services > Credentials > your client > add a new secret and disable this one.",
        exact_token!(r"GOCSPX-[A-Za-z0-9_-]{28}"),
    ),
    service(
        "google-oauth-token",
        High,
        "A Google OAuth access token. It works for about an hour",
        "Remove the access of the app at myaccount.google.com/permissions.",
        token!(r"ya29\.[A-Za-z0-9_-]{30,}"),
    ),
    service(
        "digitalocean-token",
        Critical,
        "A DigitalOcean access or refresh token",
        "DigitalOcean: API > Tokens > delete the token.",
        exact_token!(r"do[opr]_v1_[a-f0-9]{64}"),
    ),
    service(
        "heroku-api-key",
        Critical,
        "A Heroku API key",
        "Heroku: Account settings > API Key > Regenerate, or `heroku authorizations:revoke`.",
        token!(r"HRKU-AA[A-Za-z0-9_-]{50,}"),
    ),
    service(
        "cloudflare-origin-key",
        High,
        "A Cloudflare Origin CA key",
        "Cloudflare: My Profile > API Tokens > Origin CA Key > Change.",
        exact_token!(r"v1\.0-[a-f0-9]{24}-[a-f0-9]{146}"),
    ),
    service(
        "fly-token",
        High,
        "A Fly.io access token",
        "Run `fly tokens list` and then `fly tokens revoke`.",
        token!(r"fo1_[A-Za-z0-9_-]{43}|fm1[ar]_[A-Za-z0-9+/]{100,}|fm2_[A-Za-z0-9+/]{100,}"),
    ),
    service(
        "netlify-token",
        High,
        "A Netlify access token",
        "Netlify: User settings > Applications > Personal access tokens.",
        token!(r"nfp_[A-Za-z0-9]{36,}"),
    ),
    // Secret stores and infrastructure tools.
    service(
        "vault-token",
        Critical,
        "A HashiCorp Vault token",
        "Run `vault token revoke` with the token or its accessor.",
        token!(r"hv[sbr]\.[A-Za-z0-9_-]{24,}"),
    ),
    service(
        "terraform-cloud-token",
        Critical,
        "An HCP Terraform or Terraform Enterprise token",
        "HCP Terraform: the Tokens page of the user, team or organization.",
        token!(r"[A-Za-z0-9]{14}\.atlasv1\.[A-Za-z0-9_=-]{60,}"),
    ),
    service(
        "pulumi-token",
        High,
        "A Pulumi access token",
        "Pulumi Cloud: Personal access tokens > delete the token.",
        exact_token!(r"pul-[a-f0-9]{40}"),
    ),
    service(
        "doppler-token",
        High,
        "A Doppler token",
        "Doppler: the Tokens page of the account, or the Access page of the config.",
        token!(r"dp\.(?:pt|st|ct|sa|scim|audit)\.(?:[a-z0-9_-]{2,35}\.)?[A-Za-z0-9]{40,44}"),
    ),
    service(
        "onepassword-token",
        Critical,
        "A 1Password service account token",
        "1Password: Developer > Service accounts > your account > Rotate or revoke token.",
        token!(r"ops_eyJ[A-Za-z0-9+/_-]{250,}"),
    ),
    // Databases and data platforms.
    service(
        "databricks-token",
        High,
        "A Databricks personal access token",
        "Databricks: Settings > Developer > Access tokens > Revoke.",
        exact_token!(r"dapi[a-f0-9]{32}(?:-[0-9])?"),
    ),
    service(
        "supabase-key",
        Critical,
        "A Supabase secret key or access token",
        "Supabase: Project settings > API keys, or Account > Access tokens.",
        token!(r"sbp_[a-f0-9]{40}|sb_secret_[A-Za-z0-9_-]{20,}"),
    ),
    service(
        "planetscale-token",
        High,
        "A PlanetScale token or database password",
        "PlanetScale: Settings > Service tokens, or the Passwords page of the database.",
        token!(r"pscale_(?:tkn|pw|oauth)_[A-Za-z0-9_=.-]{32,}"),
    ),
    // Payments.
    service(
        "stripe-webhook-secret",
        High,
        "The secret that signs Stripe webhooks. With it, events can be forged",
        "Stripe dashboard: Developers > Webhooks > your endpoint > Roll secret.",
        token!(r"whsec_[A-Za-z0-9+/]{32,}={0,2}"),
    ),
    service(
        "square-token",
        Critical,
        "A Square access token or application secret",
        "Square Developer Console: your application > Credentials > Replace.",
        token!(r"sq0(?:atp|csp)-[A-Za-z0-9_-]{22,43}"),
    ),
    service(
        "braintree-token",
        Critical,
        "A PayPal Braintree access token",
        "Remove the access of the application in the Braintree or PayPal control panel.",
        r"(access_token\$(?:production|sandbox)\$[a-z0-9]{16}\$[a-f0-9]{32})",
    ),
    service(
        "shopify-token",
        High,
        "A Shopify access token or shared secret",
        "Shopify: Settings > Apps > your app. Uninstall the app or rotate its secret.",
        exact_token!(r"shp(?:at|ca|pa|ss)_[A-Fa-f0-9]{32}"),
    ),
    service(
        "flutterwave-key",
        High,
        "A Flutterwave secret key",
        "Flutterwave dashboard: Settings > API > generate new keys.",
        exact_token!(r"FLWSECK(?:_TEST)?-[A-Za-z0-9]{32}-X"),
    ),
    // Messaging and mail.
    service(
        "slack-app-token",
        High,
        "A Slack app-level token",
        "Slack: api.slack.com/apps > your app > Basic Information > App-Level Tokens > Revoke.",
        token!(r"xapp-[0-9]-[A-Z0-9]+-[0-9]+-[A-Za-z0-9]{32,}"),
    ),
    random_token(service(
        "discord-bot-token",
        High,
        "A Discord bot token",
        "Discord developer portal: your application > Bot > Reset Token.",
        token!(r"[MNO][A-Za-z0-9_-]{23,25}\.[A-Za-z0-9_-]{6}\.[A-Za-z0-9_-]{27,38}"),
    )),
    service(
        "discord-webhook",
        Medium,
        "A Discord webhook address. Anyone who knows it can post messages",
        "Discord: Server settings > Integrations > Webhooks > Delete.",
        r"discord(?:app)?\.com/api/(?:v[0-9]+/)?webhooks/([0-9]{17,20}/[A-Za-z0-9_-]{60,})",
    ),
    service(
        "teams-webhook",
        Medium,
        "A Microsoft Teams webhook address. Anyone who knows it can post messages",
        "Teams: the Connectors or Workflows page of the channel > remove the webhook.",
        r"webhook\.office\.com/webhookb2/([a-f0-9-]{36}@[a-f0-9-]{36}/IncomingWebhook/[a-f0-9]{32}/[a-f0-9-]{36})",
    ),
    service(
        "sendgrid-key",
        High,
        "A SendGrid API key",
        "SendGrid: Settings > API Keys > delete the key.",
        exact_token!(r"SG\.[A-Za-z0-9_-]{22}\.[A-Za-z0-9_-]{43}"),
    ),
    service(
        "mailgun-key",
        High,
        "A Mailgun API key",
        "Mailgun: Account settings > API security > delete the key.",
        exact_token!(r"key-[a-f0-9]{32}"),
    ),
    service(
        "mailchimp-key",
        High,
        "A Mailchimp API key",
        "Mailchimp: Profile > Extras > API keys > Revoke.",
        exact_token!(r"[a-f0-9]{32}-us[0-9]{1,2}"),
    ),
    service(
        "brevo-key",
        High,
        "A Brevo API or SMTP key",
        "Brevo: SMTP & API > delete the key.",
        token!(r"xkeysib-[a-f0-9]{64}-[A-Za-z0-9]{16}|xsmtpsib-[a-f0-9]{64}-[A-Za-z0-9]{16}"),
    ),
    service(
        "resend-key",
        High,
        "A Resend API key",
        "Resend: API Keys > delete the key.",
        exact_token!(r"re_[A-Za-z0-9]{8}_[A-Za-z0-9]{24}"),
    ),
    // Package registries.
    service(
        "pypi-token",
        Critical,
        "A PyPI token. It may allow publishing packages",
        "PyPI: Account settings > API tokens > Remove.",
        token!(r"pypi-Ag(?:EIcHlwaS5vcmc|ENdGVzdC5weXBpLm9yZw)[A-Za-z0-9_-]{50,}"),
    ),
    service(
        "rubygems-key",
        Critical,
        "A RubyGems API key. It may allow publishing packages",
        "RubyGems: Settings > API keys > delete the key.",
        exact_token!(r"rubygems_[a-f0-9]{48}"),
    ),
    random_token(service(
        "crates-io-token",
        Critical,
        "A crates.io token. It may allow publishing packages",
        "crates.io: Account settings > API Tokens > Revoke.",
        exact_token!(r"cio[A-Za-z0-9]{32}"),
    )),
    service(
        "nuget-key",
        Critical,
        "A NuGet API key. It may allow publishing packages",
        "nuget.org: API Keys > delete the key.",
        exact_token!(r"oy2[a-z0-9]{43}"),
    ),
    service(
        "clojars-token",
        Critical,
        "A Clojars deploy token. It may allow publishing packages",
        "Clojars: Tokens > Disable.",
        exact_token!(r"CLOJARS_[a-z0-9]{60}"),
    ),
    service(
        "docker-token",
        Critical,
        "A Docker Hub access token. It may allow publishing images",
        "Docker Hub: Account settings > Personal access tokens > Delete.",
        token!(r"dckr_[op]at_[A-Za-z0-9_-]{20,}"),
    ),
    service(
        "artifactory-key",
        Critical,
        "A JFrog Artifactory key or reference token",
        "Artifactory: the user profile, or Administration > Access tokens > Revoke.",
        exact_token!(r"AKCp[A-Za-z0-9]{69}|cmVmd[A-Za-z0-9]{59}"),
    ),
    // Development and monitoring services.
    service(
        "gitlab-other-token",
        High,
        "A GitLab deploy, runner, trigger or similar token",
        "GitLab: the settings page of the project or group that created the token.",
        token!(r"gl(?:dt|rt|cbt|ptt|ft|soat|imt|agent|ffct)-[A-Za-z0-9_-]{20,}"),
    ),
    service(
        "atlassian-token",
        High,
        "An Atlassian or Bitbucket token",
        "Atlassian: id.atlassian.com > Security > API tokens, or Bitbucket: Personal settings > App passwords.",
        token!(r"ATATT3[A-Za-z0-9_=-]{100,}|ATBB[A-Za-z0-9]{32}"),
    ),
    service(
        "linear-key",
        High,
        "A Linear API key",
        "Linear: Settings > Security & access > Personal API keys > Revoke.",
        exact_token!(r"lin_api_[A-Za-z0-9]{40}"),
    ),
    service(
        "notion-token",
        High,
        "A Notion integration token",
        "Notion: Settings > Integrations > your integration > Refresh the secret.",
        token!(r"ntn_[A-Za-z0-9]{40,}"),
    ),
    service(
        "figma-token",
        High,
        "A Figma personal access token",
        "Figma: Settings > Security > Personal access tokens > Revoke.",
        token!(r"figd_[A-Za-z0-9_-]{40,}"),
    ),
    service(
        "airtable-token",
        High,
        "An Airtable personal access token",
        "Airtable: airtable.com/create/tokens > delete the token.",
        exact_token!(r"pat[A-Za-z0-9]{14}\.[a-f0-9]{64}"),
    ),
    service(
        "postman-key",
        High,
        "A Postman API key",
        "Postman: Settings > API keys > Revoke.",
        exact_token!(r"PMAK-[a-f0-9]{24}-[a-f0-9]{34}"),
    ),
    service(
        "sentry-token",
        High,
        "A Sentry token",
        "Sentry: Settings > Auth tokens > Revoke.",
        token!(r"sntry[su]_[A-Za-z0-9+/=_-]{40,}"),
    ),
    service(
        "grafana-token",
        High,
        "A Grafana service account or cloud token",
        "Grafana: Administration > Service accounts, or Grafana Cloud: Access policies.",
        token!(r"glsa_[A-Za-z0-9]{32}_[A-Fa-f0-9]{8}|glc_[A-Za-z0-9+/]{32,}={0,2}"),
    ),
    service(
        "new-relic-key",
        High,
        "A New Relic user key",
        "New Relic: API keys > delete the key.",
        exact_token!(r"NRAK-[A-Z0-9]{27}"),
    ),
    service(
        "dynatrace-token",
        High,
        "A Dynatrace token",
        "Dynatrace: Access tokens > delete the token.",
        exact_token!(r"dt0[a-z][0-9]{2}\.[A-Z0-9]{24}\.[A-Z0-9]{64}"),
    ),
    // Machine learning services.
    service(
        "hugging-face-token",
        High,
        "A Hugging Face token",
        "Hugging Face: Settings > Access Tokens > Invalidate.",
        exact_token!(r"hf_[A-Za-z0-9]{34}"),
    ),
    service(
        "replicate-token",
        High,
        "A Replicate API token",
        "Replicate: Account settings > API tokens > Disable.",
        exact_token!(r"r8_[A-Za-z0-9]{37}"),
    ),
    service(
        "groq-key",
        High,
        "A Groq API key",
        "Groq console: API Keys > delete the key.",
        exact_token!(r"gsk_[A-Za-z0-9]{52}"),
    ),
    service(
        "openrouter-key",
        High,
        "An OpenRouter API key",
        "OpenRouter: Keys > delete the key.",
        exact_token!(r"sk-or-v1-[a-f0-9]{64}"),
    ),
    service(
        "perplexity-key",
        High,
        "A Perplexity API key",
        "Perplexity: Settings > API > delete the key.",
        exact_token!(r"pplx-[A-Za-z0-9]{48}"),
    ),
    literal(service(
        "url-parameter",
        Medium,
        "A password or key in the parameters of a URL. Servers often write URLs to logs",
        "Change the password or key at the service in the URL.",
        r#"(?i)[?&](?:password|passwd|pwd|(?:access_|auth_)?token|api_?key|client_secret)=([^\s&"'`#<>(){}\[\],;\\]{8,})"#,
    )),
];
