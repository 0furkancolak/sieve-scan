<p align="center"><img src="assets/logo/logo.svg" width="180" alt="Üstünde bir anahtar kalmış yuvarlak elek"></p>

# sieve-scan

[English](README.en.md)

Kodda unutulmuş şifre ve anahtarları arayan küçük bir komut satırı aracı. Bir dizini, tek bir dosyayı, standart
girdiyi, git'e eklenmiş (staged) dosyaları, bir dalın eklediği satırları ya da bütün git geçmişini tarar. Bulduğu
değeri hiçbir zaman tam yazmaz ve hiçbir servise göndermez. Bir şey bulduğunda sıfırdan farklı kodla çıktığı için
pre-commit kancası olarak kullanılabilir.

## Kurulum

**macOS ve Linux**, [Homebrew](https://brew.sh) ile. Mac paketi Apple Silicon ve Intel işlemcide çalışır:

```sh
brew install 0furkancolak/tap/sieve-scan
```

**Windows**, [Scoop](https://scoop.sh) ile:

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install sieve-scan
```

Kurulum dosyaları [son sürümün sayfasında](https://github.com/0furkancolak/sieve-scan/releases/latest): Windows için `-setup.exe`, Debian ve Ubuntu için `.deb`. Windows dosyası imzasız olduğu için ilk açılışta uyarı çıkar.

git modları için `git` gerekir.

**Paketten:** Yayımlanan sürümlerin paketleri
[Releases](https://github.com/0furkancolak/sieve-scan/releases) sayfasındadır: macOS (Apple Silicon ve Intel)
ve Windows (x86_64) için `.zip`, Linux (x86_64, glibc 2.35 ya da yenisi) için `.tar.gz`. `SHA256SUMS` dosyasıyla paketin bozulmadığı denetlenebilir.

```sh
sha256sum --check --ignore-missing SHA256SUMS
tar -xzf sieve-scan-*-x86_64-unknown-linux-gnu.tar.gz
install -D sieve-scan-*-x86_64-unknown-linux-gnu/sieve-scan ~/.local/bin/sieve-scan
```

macOS'ta (`sha256sum` yoksa `shasum -a 256` kullanılabilir):

```sh
unzip sieve-scan-*-universal-apple-darwin.zip
mkdir -p ~/.local/bin
install -m 755 sieve-scan-*-universal-apple-darwin/sieve-scan ~/.local/bin/sieve-scan
```

`~/.local/bin` macOS'ta `PATH` içinde değildir, eklemeniz gerekebilir. Mac paketi imzalı ve Apple
onaylıdır. Windows paketi imzasızdır, elle indirilirse Windows ilk açılışta uyarır.

**Kaynaktan:** Rust 1.89 ya da yenisi gerekir. Repo dizininde şu komutu çalıştırabilirsiniz:

```sh
cargo install --locked --path .
```

## Çalıştırma

```console
$ sieve-scan proje
.env:1: unquoted-assignment ****
src/config.rs:2: github-token ghp_****
findings: 2, files scanned: 3, skipped: 1 binary, 0 too large, 0 unreadable
severity: 1 critical, 1 medium
hint: for a false alarm, add a `sieve-scan:allow` comment to the line or a path to .sieve-scan-allow, see --help
```

| Komut | Ne yapar |
| --- | --- |
| `sieve-scan [YOL]` | Dizini ya da tek dosyayı tarar. Yol verilmezse bulunulan dizini kullanır. |
| `sieve-scan -` | Standart girdiyi tarar. |
| `sieve-scan --staged` | Commit'e girecek dosyaları git index'inden okuyup tarar. |
| `sieve-scan --staged --added-only` | Bunların yalnızca yeni eklenen satırlarını bildirir. |
| `sieve-scan --diff origin/main` | Bulunulan dalın `origin/main`'den ayrıldıktan sonra eklediği satırları tarar. |
| `sieve-scan --history` | Bütün dal ve etiketlerin geçmişini, commit iletileriyle birlikte tarar. |
| `sieve-scan --history --since main` | Yalnızca bulunulan dalın `main` içinde olmayan commit'lerini tarar. |
| `sieve-scan rules` | Kuralları ve önem derecelerini listeler. |
| `sieve-scan explain github-token` | Kuralın ne bulduğunu ve değer sızdıysa ne yapılacağını yazar. |
| `sieve-scan init` | Örnek bir `.sieve-scan-allow` dosyası oluşturur. Var olan dosyaya dokunmaz. |
| `sieve-scan hook` | Pre-commit kancasının metnini yazar, kurmaz. |
| `sieve-scan completions bash` | Kabuk tamamlama betiğini yazar (`bash`, `zsh`, `fish`). |

Tamamlama bash'te `eval "$(sieve-scan completions bash)"` satırıyla yüklenebilir; bu satır macOS'un bash 3.2'sinde de
çalışır. zsh ve fish için dosyanın yeri betiğin başında yazar.

`rules` gibi bir ad aynı zamanda bir dizininizse araç tarama yapmadan hata verir; `sieve-scan ./rules`
yazabilirsiniz.

| Seçenek | Ne yapar |
| --- | --- |
| `--respect-gitignore` | git'in yok saydığı dosyaları atlar. Yok sayılsa da git'e eklenmiş olanlar taranır. |
| `--baseline DOSYA` | Dosyadaki bilinen bulguları bildirmez. |
| `--write-baseline DOSYA` | Şu anki bütün bulguları kabul edip dosyaya yazar. |
| `--reason METİN`, `--until 2027-01-31` | `--write-baseline` ile, yeni kabul edilenlerin nedenini ve son gününü yazar. |
| `--fail-on high` | Yalnızca bu derecede ve üstündeki bulgular 1 koduyla çıkar (varsayılan `low`). |
| `--format BİÇİM` | `text`, `json`, `sarif`, `html` ya da `github`. |
| `--archives` | zip, tar ve gzip dosyalarının içini de tarar. |
| `--max-size 20M` | Dosya boyutu sınırını değiştirir (varsayılan 5M, en çok 1G). |
| `--timeout 10` | git 10 saniye yanıt vermezse durur (varsayılan 30, en çok 3600). |
| `--version`, `--help` | Sürümü ya da bütün seçenekleri yazar. |

Bulgular standart çıktıya, özet ve uyarılar standart hataya yazılır. Uzun taramalarda terminalde bir ilerleme satırı
görünür; çıktı terminale gitmiyorsa yazılmaz.

| Çıkış kodu | Anlamı |
| --- | --- |
| 0 | Bir şey bulunmadı. |
| 1 | En az bir bulgu var (`--fail-on` verilmişse o derecede ya da üstünde). |
| 2 | Tarama yapılamadı ya da bazı dosyalar okunamadı. |

### Önem derecesi

| Derece | Örnek |
| --- | --- |
| `critical` | Özel anahtarlar, GitHub, npm ve Stripe anahtarları |
| `high` | Diğer hizmetlerin token'ları, bağlantı adresindeki şifreler |
| `medium` | `password = "..."` gibi atamalar, JWT |
| `low` | Yalnızca rastgele göründüğü için bildirilen metin |

Bir kuralın derecesi `.sieve-scan-allow` içinde `severity <kural> <derece>` ile değiştirilebilir. Klasik GitHub
token'larının (`ghp_` gibi) sonundaki sağlama toplamı denetlenir. Toplam tutmuyorsa bulgu yine yazılır ama `low` sayılır,
çünkü büyük olasılıkla uydurmadır.

### Git geçmişi

```console
$ sieve-scan --history
8f7f0a3c91de:src/config.rs:2: github-token ghp_****
findings: 1, files scanned: 214, skipped: 3 binary, 0 too large, 0 unreadable
severity: 1 critical
```

Satır, commit'in ilk 12 karakteriyle başlar. İletideki bulgularda yol yerine `<commit message>` yazar. Aynı
içerik bir kez taranır. Bir dosyada aynı kalan değer yalnızca ilk göründüğü commit için yazılır. Silinmiş olsa da
geçmişte duran bir anahtar açığa çıkmış sayılmalı ve değiştirilmelidir.

### Dal değişiklikleri

`--diff` ve `--added-only`, dosyanın yeni halindeki bir bulguyu yalnızca satır ya da değer eski halinde yoksa bildirir.
Taşınan bir satır yeni sayılmaz, adı değişen dosya eski haliyle karşılaştırılır. `--diff` yalnızca commit edilmiş
içeriğe bakar.

### JSON çıktısı

```json
{
  "findings": [
    {"commit": null, "path": "src/config.rs", "line": 2, "rule": "github-token", "severity": "critical", "checksum": null, "masked": "ghp_****"}
  ],
  "same_value": [],
  "accepted": 0,
  "files_scanned": 3,
  "skipped_binary": 1,
  "skipped_too_large": [],
  "unreadable": [],
  "warnings": []
}
```

`commit` yalnızca geçmiş taramasında doludur ve tam yazılır. `checksum` denetlenebilen token'larda `"valid"` ya da
`"mismatch"` olur. `same_value`, birden çok yerde geçen her değerin yerlerini listeler; değerin kendisi yazılmaz.
Tarama yapılamazsa standart çıktı boş kalır, hata standart hataya yazılır.

### SARIF, GitHub ve HTML

- `--format sarif`: GitHub kod taraması gibi araçların okuduğu SARIF 2.1.0 biçimi.
- `--format github`: GitHub Actions içinde bulguları dosyanın yanında gösteren açıklama satırları.
- `--format html`: Tek dosyalık rapor. Betik içermez ve dışarıdan bir şey yüklemez.

```sh
sieve-scan --format html > rapor.html
sieve-scan --diff origin/main --format github
```

Geçmişte ya da standart girdide bulunan değerlerin SARIF ve GitHub çıktısında dosya konumu yoktur; yer, açıklamada
yazar. SARIF ve GitHub yolları depo köküne göre beklediği için araç kökte çalıştırılmalıdır.

### Taban dosyası

Eski bulguları olan bir projede aracı kullanmaya başlamak için o anki bulgular kabul edilebilir:

```console
$ sieve-scan --write-baseline .sieve-scan-baseline
$ sieve-scan --baseline .sieve-scan-baseline
```

Bundan sonra yalnızca yeni bulgular 1 koduyla çıkar. Satırın yeri değişse de bulgu kabul edilmiş kalır; değer ya da
dosya yolu değişirse yeni sayılır. Eski sürümlerin yazdığı dosyalar geçerlidir: aynı değeri artık daha özel bir kural
bulsa da kayıt tutar. Yollar tarama köküne göre yazıldığı için dosya aynı kökle kullanılmalıdır.
`--staged` ve `--history` yolları depo köküne göre yazar.

Neden kabul edildikleri ve ne zamana kadar geçerli oldukları da yazılabilir:

```console
$ sieve-scan --write-baseline .sieve-scan-baseline --reason "deneme sunucusu" --until 2027-01-31
```

Bu bilgi yalnızca yeni kabul edilenlere eklenir ve dosyada kaydın altında durur; elle de düzenlenebilir. Son gün
geçince (UTC) bulgu yeniden bildirilir. Dosyayı `--until` vermeden güncellemek süreyi uzatmaz.

Dosyada değerin kendisi değil, Argon2id ile hesaplanan tuzlanmış parmak izi durur. **Bu, kısa ve tahmin edilebilir
şifreleri tam korumaz:** Dosyayı ele geçiren biri olası şifreleri tek tek deneyebilir. Argon2id her denemeyi
yavaşlatır (yaklaşık 19 MiB bellek), ama yaygın bir şifre yine de bulunabilir. Rastgele üretilmiş anahtarlar için bu
risk yoktur. Kabul edilen şifreleri yine de değiştirmeniz önerilir.

### Pre-commit kancası

Araç kancayı kendisi kurmaz, metnini `sieve-scan hook` ile yazar. Projenizde `.git/hooks/pre-commit`
dosyasını şu içerikle oluşturabilirsiniz:

```sh
#!/bin/sh
exec sieve-scan --staged
```

Windows dışında dosyanın çalıştırılabilir olması gerekir: `chmod +x .git/hooks/pre-commit`. Bundan sonra bulgu varken
`git commit` durur. Grafik arayüzlü git programları kabuğunuzun `PATH` değerini kullanmayabilir; kanca `sieve-scan`
bulunamadı derse programın tam yolunu yazabilirsiniz. Kancayı tek seferliğine atlamak için `git commit --no-verify` kullanılabilir.

### İzin listesi

Yanlış alarmlar üç yolla susturulabilir:

- **Satır:** Satırın herhangi bir yerine `sieve-scan:allow` yorumu eklenir. Yalnızca o satırı etkiler.
  `sieve-scan:allow until=2027-01-31` yazılırsa o günden sonra geçersiz olur.
- **Yol ve kural:** Taranan dizinin kökündeki `.sieve-scan-allow` dosyasına yazılır. Tek dosya ve standart girdi
  için bulunulan dizindeki dosya kullanılır.

```text
# Bir dizinin tamamı
path tests/fixtures/
# Her derinlikteki .snap dosyaları
path **/*.snap
# Bir kuralın tamamı
rule high-entropy
```

Yollar tarama köküne göredir. `*` ve `?` tek bir dizin adının içinde kalır, `**` dizinleri de aşar. Hatalı satır
veya bilinmeyen kural adı taramayı durdurur; böylece yazım hatası sessizce geçmez.

`--staged` modunda izin listesi de index'ten okunur. Dosyayı değiştirdikten sonra `git add .sieve-scan-allow`
çalıştırmadıkça değişiklik etkili olmaz. `--history` de aynı dosyayı kullanır.

Bir alt dizinin kendi ayar dosyası, kökteki dosyada `include servisler/api` satırı varsa kullanılır. O dosyanın yalnızca
`path` ve `rule` satırları olabilir ve yalnızca kendi dizinini etkiler. Alt dizindeki dosyalar kendiliğinden okunmaz;
yoksa projeye kopyalanan bir üçüncü taraf kodu kendi bulgularını gizleyebilirdi.

### Kendi kurallarınız

Aynı dosyada `define` ile kural eklenebilir. Önce ad, sonra düzenli ifade yazılır:

```text
define acme-key \bACME-[0-9]{4}-[0-9]{4}\b
define acme-login login=(\S{12,})
```

İfadede grup varsa gizli değer ilk gruptur, yoksa eşleşmenin tamamıdır. Bu kurallar hazır kurallardan önce çalışır.
Ad küçük harf, rakam ve `-` içerebilir. Her satır ayrı tarandığı için ifade satır sonunu aşamaz. Sözdizimi Rust'ın
[regex](https://docs.rs/regex/latest/regex/#syntax) kütüphanesininkidir. En çok 100 kural
eklenebilir. Derecesi `high` olur, `severity` ile değiştirilebilir.

## Nasıl çalışır

1. Dosyalar toplanır. Dizin modunda alt dizinler gezilir, `.git` atlanır, sembolik bağlar izlenmez. Staged
   modunda liste `git diff --cached`, içerik tek bir `git cat-file --batch` sürecinden okunur. Çalışma
   dizinindeki kopyaya bakılmaz. Geçmiş ve dal modlarında `git rev-list` ve `git diff-tree` çıktısı akış olarak okunur;
   bellekte yalnızca görülen içeriklerin kimlikleri, bulgular ve sıradaki en çok 16 MiB'lık küme tutulur. Dosyalar
   bütün çekirdeklerde (en çok 16) paralel taranır; çıktının sırası değişmez.
2. İlk 8000 baytında sıfır baytı olan dosyalar ikili sayılıp atlanır. Sınırdan büyük metin dosyaları uyarı
   yazılarak atlanır. Bayt sırası işareti (BOM) olan UTF-16 dosyalar UTF-8'e çevrilir.
3. Her satır aşağıdaki kurallardan geçer. Aynı değer birden çok kurala uyarsa yalnızca en özel kural yazılır.
4. İzin listesi ve taban dosyası uygulanır, değer maskelenir. 20 bayttan kısa değerler tamamen gizlenir, uzunların
   yalnızca ilk 4 baytı görünür. Uzunluk hiç gösterilmez. Aynı değerin tekrarlandığı yerler özette yazılır.

| Kural | Aradığı |
| --- | --- |
| `private-key`, `putty-private-key`, `ssh2-private-key`, `age-secret-key`, `jwk-private-key` | Özel anahtarlar |
| `aws-...`, `azure-...`, `google-...`, `digitalocean-token`, `heroku-api-key`, `cloudflare-origin-key`, `fly-token`, `netlify-token` | Bulut hizmetleri |
| `vault-token`, `terraform-cloud-token`, `pulumi-token`, `doppler-token`, `onepassword-token` | Sır depoları ve altyapı araçları |
| `databricks-token`, `supabase-key`, `planetscale-token` | Veri hizmetleri |
| `stripe-...`, `square-token`, `braintree-token`, `shopify-token`, `flutterwave-key` | Ödeme ve satış |
| `npm-token`, `pypi-token`, `rubygems-key`, `crates-io-token`, `nuget-key`, `clojars-token`, `docker-token`, `artifactory-key` | Paket depoları |
| `github-token`, `gitlab-...`, `atlassian-token`, `linear-key`, `notion-token`, `figma-token`, `airtable-token`, `postman-key` | Geliştirme ve ekip hizmetleri |
| `sentry-token`, `grafana-token`, `new-relic-key`, `dynatrace-token` | İzleme hizmetleri |
| `slack-...`, `discord-...`, `telegram-bot-token`, `teams-webhook`, `sendgrid-key`, `mailgun-key`, `mailchimp-key`, `brevo-key`, `resend-key` | Mesajlaşma ve e-posta |
| `anthropic-api-key`, `openai-api-key`, `hugging-face-token`, `replicate-token`, `groq-key`, `openrouter-key`, `perplexity-key` | Yapay zekâ hizmetleri |
| `jwt` | İmzalı JSON Web Token |
| `url-password` | `sema://kullanici:<sifre>@sunucu` biçimindeki şifreler |
| `url-parameter` | `?api_key=...` gibi adres parametreleri |
| `authorization-header` | `Authorization: Bearer ...` (ayrıca `Basic` ve `Token`) |
| `xml-element` | `<password>...</password>` gibi öğeler |
| `command-argument` | `--password ...` gibi, boşlukla verilen komut seçenekleri |
| `connection-string` | `"Server=...;Password=..."` gibi, tırnak içindeki bağlantı dizgileri |
| `quoted-assignment` | `password = "..."` gibi, tırnak içinde atanan veya karşılaştırılan değerler; `config["password"] = "..."`, `b"..."` ve Go'daki `var password string = "..."` dahil |
| `php-define` | PHP'de `define('DB_PASSWORD', '...')` |
| `unquoted-assignment` | `.env` ve YAML'daki gibi tırnaksız değerler |
| `converted-assignment` | `String::from("...")`, `[]byte("...")` gibi, dönüştürülüp atanan değerler |
| `named-argument` | `setenv("PASSWORD", "...")` gibi, adından sonra işleve verilen değerler |
| `secret-setter` | `set_password("...")`, `.password("...")` gibi, adı gizli bir adla biten işleve verilen değerler |
| `high-entropy` | Adı ne olursa olsun rastgele görünen 32 ile 200 karakter arası metin |

`high-entropy`, bayt başına Shannon entropisi en az 4,5 bit olan ve küçük harf, büyük harf ve rakamı birlikte
içeren metni bildirir. Onaltılık özetler (commit, SHA-256) bu eşiğe ulaşamaz.

git her yanıtı `--timeout` süresi içinde vermelidir. Süre dolarsa git süreci sonlandırılır ve tarama 2 koduyla
biter.

## Sınırlar

- Hizmet biçimleri belgelere, bilinen örneklere ve Gitleaks kurallarına göre yazıldı, uydurma değerlerle denendi. Gerçek anahtarlarla
  denenmedi; hizmet biçimi değiştirirse kural eskir. Sağlama toplamı yalnızca klasik GitHub token'larında denetlenir.
- Kurallar kalıba dayanır. Yanlış alarm ve gözden kaçan değer olabilir; bulunan anahtarın geçerli olup olmadığı
  denenmez.
- Commit iletisinde bağlantı bulunan satırlara `high-entropy` uygulanmaz, çünkü adreslerde rastgele kimlikler olağandır.
- `--history` etiket iletilerini ve hiçbir dal ya da etiketten erişilemeyen commit'leri taramaz. Sığ klonda (CI
  hizmetlerinde yaygındır) eksik commit'ler taranamaz ve bunun için uyarı yazılır.
- `--history` sonuçta bütün ebeveynlerinden farklı olan birleştirme değişikliklerini de tarar, ama aynı dosyadaki aynı
  değer farklı commit'lerde ya da satırlarda bir kez yazılır.
- `--staged`, değişen satırları değil, eklenmiş dosyanın tamamını tarar. Dosyadaki eski bir değer de bildirilir.
- Dizin modu, `--respect-gitignore` verilmedikçe `.gitignore` dosyasına bakmaz, çünkü `.env` gibi dosyalar genellikle
  oradadır. Bu seçenek git deposu ister ve alt modüllerle iç içe depolara girmez.
- `--diff` ve `--added-only`, dosyada zaten olan bir satırın ikinci kopyasını bildirmez. `--diff` iki dalın ortak
  geçmişini ister; sığ klonda çalışmayabilir.
- `--archives` yalnızca zip (jar gibi türevleri dahil), tar ve gzip açar. Arşiv en çok 64 MiB, açılmış içerik en çok
  512 MiB, iç içe arşiv en çok 3 kattır. Bozuk ya da şifreli arşiv okunamadı sayılır ve başka bulgu yoksa 2 koduyla
  çıkılır. Paralel taramada her çekirdek kendi arşivini bellekte tutar.
- Adres parametresi kuralı, README'lerdeki rozet bağlantılarının (`badge.svg?token=...`) herkese açık token'larını da
  bildirir.
- Bilinen bulgunun aynı dosyaya eklenen ikinci kopyası taban dosyasına göre yeni sayılmaz. Taban dosyası her zaman
  verilen yoldan okunur, index'ten okunmaz.
- Parmak izi hesabı bilerek yavaştır. Dört çekirdekli bir makinede 12.600 kayıtlık taban dosyası yaklaşık 55 saniyede
  yazıldı.
- `.sieve-scan-allow` taranan dizinin kökünden okunur, üst dizinlerde aranmaz. Alt dizindekiler `include` ister.
- Atama kuralları 8 karakterden kısa, boşluk içeren ya da yalnızca harften oluşan değerleri bildirmez. Uzunluk
  karakterle ölçülür ve bütün alfabeler harf sayılır; ASCII dışındaki noktalama ve emoji de buna dahildir. `_`, `-`,
  `.`, `/` ve `:` tek başına değeri şifre saydırmaz.
- Tırnaksız değerlerde nokta, virgül, parantez gibi işaretler kod sayılır ve bildirilmez.
- Boşluk kullanmayan dillerde rakam içeren düz metin (`"密码至少8个字符"` gibi) yanlış alarm verebilir, çünkü
  harf ve rakamdan oluşan bir şifreden ayırt edilemez.
- `ad: Tür = değer` ve `modül::Tür` biçimindeki türler bildirilmez. Adında rakam olan bir tür satırın sonunda tek
  başına kalırsa (`token: Pkcs8V1Der`) bildirilir, çünkü YAML'daki bir şifreyle aynı görünür.
- `{dizin}/anahtar-1.pem` gibi yer tutuculu dosya yolları bildirilmez. Yer tutucusuz ve rakam içeren yollar
  bildirilebilir.
- Sembolik bağlar ve alt modüller hiçbir modda taranmaz.
- Atama kuralları adında `password`, `passwd`, `pwd`, `passphrase`, `secret`, `token`, `credential`, `api_key`,
  `access_key`, `private_key`, `auth_key`, `encryption_key`, `signing_key` veya `master_key` geçen değerlere
  bakar. `DB_PASS` ve `dbPass` biçimleri tanınır. Yalın `KEY` tanınmaz, çünkü sıradan eşlemelerde de çok geçer.
- Adı `count`, `length`, `limit`, `name`, `size`, `tokenizer` veya `type` ile biten değerler (`token_count`,
  `secretName`) atama kurallarında bildirilmez, çünkü bir şifreyi değil onun özelliğini anlatır.
- İşleve verilen bir değer şu durumlarda bildirilir: işlev yalnızca dönüştürüyorsa (`String::from`, `Some`, `[]byte`
  gibi bilinen adlar), değerin hemen önünde tırnak içinde gizli bir ad varsa ya da işlevin adı gizli bir adla
  bitiyorsa. `connect("sunucu", "sifre1")` gibi adsız değerler bildirilmez. Go'da tür olarak yalnızca `string` tanınır.
- Adında `get`, `read`, `find`, `load`, `create` gibi bir sözcük olan işlevler (`get_password("db-1")`) atlanır, çünkü
  bir ad ya da yol alırlar. `set_password("servis", "ad", sifre)` gibi ilkinden sonra yine metin alan çağrılar da
  atlanır. `check_password("...")` ve `hash_password("...")` bildirilir.
- Python'da `f"..."` içinde `{` geçen değerler çalışma anında oluştuğu için bildirilmez.
- Tırnaksız bir bağlantı dizgisinde `;` ile biten şifre bildirilmez, çünkü sıradan kod satırlarına benzer.
- Tırnaksız `pass: değer` bildirilmez, çünkü test çıktılarındaki `PASS: test_adı` satırlarına benzer.
- Tırnaksız `==` karşılaştırmaları bildirilmez, çünkü sağ taraf çoğunlukla bir değişkendir.
- `$` ile başlayıp yalnızca harf, rakam ve alt çizgiden oluşan değerler değişken sayılır. Tek tırnak içinde bu
  yalnızca büyük harfli adlar için geçerlidir; `'$ecret...'` bildirilir, çift tırnaklı veya tırnaksız hali
  bildirilmez.
- `-p` gibi kısa seçenekler bildirilmez, çünkü port ve yol gibi anlamları da vardır. `--password` ardından gelen ve
  `/` içeren değer dosya yolu sayılır.
- `Authorization` adı geçmeyen kısa bir `Bearer` değeri, düz metindeki kullanımlardan ayırt edilemediği için
  bildirilmez.
- Token önekleri bir harf veya rakama bitişikse (`xghp_...`) tanınmaz, çünkü sıradan adların içinde de geçebilir.
- Birden çok satıra bölünmüş değerler birleştirilmez. Özel anahtarlar başlık satırından tanınır.
- Bayt sırası işareti olmayan UTF-16 dosyalar sıfır baytı içerdiği için ikili sayılır.
- Dizin, staged ve geçmiş taramasında boyut sınırını aşan dosya uyarı olarak yazılır ama çıkış kodunu değiştirmez.
  Tek dosya ya da standart girdi sınırı aşarsa çıkış kodu 2 olur.
- Yollar büyük küçük harfine göre karşılaştırılır. macOS'ta disk bu farkı gözetmese de `.sieve-scan-allow` içindeki
  `path Build/` satırı `build/` dizinini kapsamaz; bulgu gizlenmez, bildirilir. `.gitignore` için git'in kendi kuralı geçerlidir.
- macOS'ta adı ayrışık Unicode (NFD) ile yazılmış bir dosya, dizin taramasında diskteki, git modlarında git'in
  birleştirdiği (NFC) adla görünür. Böyle bir ad için izin satırı ya da taban dosyası kaydı öbür modda eşleşmez ve
  bulgu yeniden bildirilir.
- Linux'ta denendi; kabuk tamamlama da Linux'taki bash, zsh ve fish
  ile denendi. macOS 27.3, Apple M4 üzerinde APFS diskte kaynaktan derlenip denendi: testler, dizin, tek dosya, standart girdi,
  git modları, taban dosyası, arşivler, çıktı biçimleri, pre-commit kancası, bash 3.2 ve zsh ile tamamlama. macOS'ta fish
  ile tamamlama, exFAT disk, grafik git programları **denenmedi**. Mac paketinin Intel bölümü Rosetta ile denendi, gerçek bir Intel Mac'te
  denenmedi.
- Windows'ta testler GitHub'ın Windows Server 2022 makinesinde koşar, araç orada elle kullanılmadı. Çıktıda ve
  `.sieve-scan-allow` içinde yollar orada da `/` ile yazılır. Pre-commit kancası Git for Windows ile çalışır. PowerShell
  için tamamlama betiği yoktur.

## Geliştirme

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Testlerdeki sahte anahtarlar çalışma anında parçalardan birleştirilir. Testler ağa çıkmaz.
Yayın adımları [docs/YAYIN.md](docs/YAYIN.md), sürüm notları [CHANGELOG.md](CHANGELOG.md) dosyasındadır. Güvenlik
açıkları için [SECURITY.md](SECURITY.md) dosyasına bakabilirsiniz.

## Lisans

[Apache-2.0](LICENSE). Bazı hizmet kurallarının kalıpları [Gitleaks](https://github.com/gitleaks/gitleaks) projesinden
uyarlandı (MIT, Copyright (c) 2019 Zachary Rice). Onun ve kullanılan kütüphanelerin lisansları
[THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt) dosyasındadır.
