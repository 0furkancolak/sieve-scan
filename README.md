# sieve-scan

Kodda unutulmuş şifre ve anahtarları arayan küçük bir komut satırı aracı (küçük bir gitleaks). Bir dizini
ya da yalnızca git'e eklenmiş (staged) dosyaları tarar. Bulduğu değeri hiçbir zaman tam yazmaz. Bir şey
bulduğunda sıfırdan farklı kodla çıktığı için pre-commit kancası olarak kullanılabilir.

## Çalıştırma

Rust ve `git` gerekir. Kurmak için `cargo install --locked --path .` komutunu kullanabilirsiniz.

```console
$ sieve-scan proje
.env:1: unquoted-assignment ****
src/config.rs:2: github-token ghp_****
findings: 2, files scanned: 3, skipped: 1 binary, 0 too large, 0 unreadable
hint: for a false alarm, add a `sieve-scan:allow` comment to the line or a path to .sieve-scan-allow, see --help
```

| Komut | Ne yapar |
| --- | --- |
| `sieve-scan [DİZİN]` | Dizini tarar. Dizin verilmezse bulunulan dizini kullanır. |
| `sieve-scan --staged` | Commit'e girecek dosyaları git index'inden okuyup tarar. |
| `sieve-scan --staged --timeout 10` | git 10 saniye yanıt vermezse durur (varsayılan 30, en çok 3600). |
| `sieve-scan --version` | Sürümü yazar. `--help` bütün seçenekleri gösterir. |

Bulgular standart çıktıya, özet ve uyarılar standart hataya yazılır.

| Çıkış kodu | Anlamı |
| --- | --- |
| 0 | Bir şey bulunmadı. |
| 1 | En az bir bulgu var. |
| 2 | Tarama yapılamadı ya da bazı dosyalar okunamadı. |

### Pre-commit kancası

Araç kancayı kendisi kurmaz. Projenizde `.git/hooks/pre-commit` dosyasını şu içerikle oluşturabilirsiniz:

```sh
#!/bin/sh
exec sieve-scan --staged
```

Dosyanın çalıştırılabilir olması gerekir: `chmod +x .git/hooks/pre-commit`. Bundan sonra bulgu varken
`git commit` durur. Kancayı tek seferliğine atlamak için `git commit --no-verify` kullanılabilir.

### İzin listesi

Yanlış alarmlar üç yolla susturulabilir:

- **Satır:** Satırın herhangi bir yerine `sieve-scan:allow` yorumu eklenir. Yalnızca o satırı etkiler.
- **Yol ve kural:** Taranan dizinin kökündeki `.sieve-scan-allow` dosyasına yazılır.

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
çalıştırmadıkça değişiklik etkili olmaz.

## Nasıl çalışır

1. Dosyalar toplanır. Dizin modunda alt dizinler gezilir, `.git` atlanır, sembolik bağlar izlenmez. Staged
   modunda liste `git diff --cached`, içerik tek bir `git cat-file --batch` sürecinden okunur. Çalışma
   dizinindeki kopyaya bakılmaz.
2. İlk 8000 baytında sıfır baytı olan dosyalar ikili sayılıp atlanır. 5 MiB'tan büyük metin dosyaları
   uyarı yazılarak atlanır.
3. Her satır aşağıdaki kurallardan geçer. Aynı değer birden çok kurala uyarsa yalnızca en özel kural yazılır.
4. İzin listesi uygulanır ve değer maskelenir. 20 bayttan kısa değerler tamamen gizlenir, uzunların yalnızca ilk
   4 baytı görünür. Uzunluk hiç gösterilmez.

| Kural | Aradığı |
| --- | --- |
| `private-key` | PEM ve PGP özel anahtar başlıkları |
| `aws-access-key-id`, `aws-secret-access-key` | AWS anahtarları |
| `github-token`, `gitlab-token`, `npm-token` | Geliştirici hizmetlerinin token'ları |
| `slack-token`, `slack-webhook`, `telegram-bot-token` | Mesajlaşma hizmetleri |
| `stripe-key`, `google-api-key`, `anthropic-api-key`, `openai-api-key` | API anahtarları |
| `jwt` | İmzalı JSON Web Token |
| `url-password` | `sema://kullanici:<sifre>@sunucu` biçimindeki şifreler |
| `authorization-header` | `Authorization: Bearer ...` (ayrıca `Basic` ve `Token`) |
| `xml-element` | `<password>...</password>` gibi öğeler |
| `command-argument` | `--password ...` gibi, boşlukla verilen komut seçenekleri |
| `connection-string` | `"Server=...;Password=..."` gibi, tırnak içindeki bağlantı dizgileri |
| `quoted-assignment` | `password = "..."` gibi, tırnak içinde atanan veya karşılaştırılan değerler; `config["password"] = "..."`, `b"..."` ve Go'daki `var password string = "..."` dahil |
| `php-define` | PHP'de `define('DB_PASSWORD', '...')` |
| `unquoted-assignment` | `.env` ve YAML'daki gibi tırnaksız değerler |
| `high-entropy` | Adı ne olursa olsun rastgele görünen 32 ile 200 karakter arası metin |

`high-entropy`, bayt başına Shannon entropisi en az 4,5 bit olan ve küçük harf, büyük harf ve rakamı birlikte
içeren metni bildirir. Onaltılık özetler (commit, SHA-256) bu eşiğe ulaşamaz.

git her yanıtı `--timeout` süresi içinde vermelidir. Süre dolarsa git süreci sonlandırılır ve tarama 2 koduyla
biter.

## Sınırlar

- Kurallar kalıba dayanır. Yanlış alarm ve gözden kaçan değer olabilir; bulunan anahtarın geçerli olup olmadığı
  denenmez.
- git geçmişi taranmaz. Yalnızca dizindeki ya da index'teki son hal okunur.
- `--staged`, değişen satırları değil, eklenmiş dosyanın tamamını tarar. Dosyadaki eski bir değer de bildirilir.
- Dizin modu `.gitignore` dosyasına bakmaz, çünkü `.env` gibi dosyalar genellikle oradadır. `target/` veya
  `node_modules/` gibi dizinler izin listesine eklenebilir.
- `.sieve-scan-allow` yalnızca taranan dizinin kökünden okunur, üst dizinlerde aranmaz.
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
- Sembolik bağlar ve alt modüller iki modda da taranmaz.
- Atama kuralları adında `password`, `passwd`, `pwd`, `passphrase`, `secret`, `token`, `credential`, `api_key`,
  `access_key`, `private_key`, `auth_key`, `encryption_key`, `signing_key` veya `master_key` geçen değerlere
  bakar. `DB_PASS` ve `dbPass` biçimleri tanınır. Yalın `KEY` tanınmaz, çünkü sıradan eşlemelerde de çok geçer.
- Adı `count`, `length`, `limit`, `name`, `size`, `tokenizer` veya `type` ile biten değerler (`token_count`,
  `secretName`) atama kurallarında bildirilmez, çünkü bir şifreyi değil onun özelliğini anlatır.
- Bir fonksiyona verilen değerler (`setenv("PASSWORD", "...")`, `String::from("...")`, `[]byte("...")`) bildirilmez;
  `define` bunun dışındadır. Go'da yalnızca `string` türü tanınır.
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
- UTF-16 dosyalar sıfır baytı içerdiği için ikili sayılır. Arşivlerin içi açılmaz.
- 5 MiB sınırı ayarlanamaz. Sınırı aşan dosya uyarı olarak yazılır ama çıkış kodunu değiştirmez.
- Yalnızca Unix benzeri sistemler hedeflenir. Linux'ta denendi. macOS'a özgü kod yoktur; kod
  Linux'ta `aarch64-apple-darwin` hedefi için tip kontrolünden geçti, ancak macOS'ta **denenmedi**.

## Geliştirme

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Testlerdeki sahte anahtarlar çalışma anında parçalardan birleştirilir. Testler ağa çıkmaz.
