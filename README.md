# sieve-scan

Kodda unutulmuş şifre ve anahtarları arayan küçük bir komut satırı aracı (küçük bir gitleaks). Bir dizini, tek bir
dosyayı, standart girdiyi, git'e eklenmiş (staged) dosyaları ya da bütün git geçmişini tarar. Bulduğu değeri hiçbir
zaman tam yazmaz. Bir şey bulduğunda sıfırdan farklı kodla çıktığı için pre-commit kancası olarak kullanılabilir.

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
| `sieve-scan [YOL]` | Dizini ya da tek dosyayı tarar. Yol verilmezse bulunulan dizini kullanır. |
| `sieve-scan -` | Standart girdiyi tarar. |
| `sieve-scan --staged` | Commit'e girecek dosyaları git index'inden okuyup tarar. |
| `sieve-scan --history` | Bütün dal ve etiketlerin geçmişini tarar. |
| `sieve-scan --history --since main` | Yalnızca bulunulan dalın `main` içinde olmayan commit'lerini tarar. |

| Seçenek | Ne yapar |
| --- | --- |
| `--respect-gitignore` | git'in yok saydığı dosyaları atlar. Yok sayılsa da git'e eklenmiş olanlar taranır. |
| `--baseline DOSYA` | Dosyadaki bilinen bulguları bildirmez. |
| `--write-baseline DOSYA` | Şu anki bütün bulguları kabul edip dosyaya yazar. |
| `--format json` | Sonucu JSON olarak yazar. |
| `--max-size 20M` | Dosya boyutu sınırını değiştirir (varsayılan 5M, en çok 1G). |
| `--timeout 10` | git 10 saniye yanıt vermezse durur (varsayılan 30, en çok 3600). |
| `--version`, `--help` | Sürümü ya da bütün seçenekleri yazar. |

Bulgular standart çıktıya, özet ve uyarılar standart hataya yazılır.

| Çıkış kodu | Anlamı |
| --- | --- |
| 0 | Bir şey bulunmadı. |
| 1 | En az bir bulgu var. |
| 2 | Tarama yapılamadı ya da bazı dosyalar okunamadı. |

### Git geçmişi

```console
$ sieve-scan --history
8f7f0a3c91de:src/config.rs:2: github-token ghp_****
findings: 1, files scanned: 214, skipped: 3 binary, 0 too large, 0 unreadable
```

Satır, commit'in ilk 12 karakteriyle başlar. Aynı içerik bir kez taranır. Bir dosyada aynı kalan değer yalnızca ilk
göründüğü commit için yazılır. Silinmiş olsa da geçmişte duran bir anahtar açığa çıkmış sayılmalı ve
değiştirilmelidir.

### JSON çıktısı

```json
{
  "findings": [
    {"commit": null, "path": "src/config.rs", "line": 2, "rule": "github-token", "masked": "ghp_****"}
  ],
  "accepted": 0,
  "files_scanned": 3,
  "skipped_binary": 1,
  "skipped_too_large": [],
  "unreadable": [],
  "warnings": []
}
```

`commit` yalnızca geçmiş taramasında doludur ve tam yazılır. Tarama yapılamazsa standart çıktı boş kalır, hata standart
hataya yazılır.

### Taban dosyası

Eski bulguları olan bir projede aracı kullanmaya başlamak için o anki bulgular kabul edilebilir:

```console
$ sieve-scan --write-baseline .sieve-scan-baseline
$ sieve-scan --baseline .sieve-scan-baseline
```

Bundan sonra yalnızca yeni bulgular 1 koduyla çıkar. Satırın yeri değişse de bulgu kabul edilmiş kalır; değer, dosya
yolu ya da kural değişirse yeni sayılır. Yollar tarama köküne göre yazıldığı için dosya aynı kökle kullanılmalıdır.
`--staged` ve `--history` yolları depo köküne göre yazar.

Dosyada değerin kendisi değil, Argon2id ile hesaplanan tuzlanmış parmak izi durur. **Bu, kısa ve tahmin edilebilir
şifreleri tam korumaz:** Dosyayı ele geçiren biri olası şifreleri tek tek deneyebilir. Argon2id her denemeyi
yavaşlatır (yaklaşık 19 MiB bellek), ama yaygın bir şifre yine de bulunabilir. Rastgele üretilmiş anahtarlar için bu
risk yoktur. Kabul edilen şifreleri yine de değiştirmeniz önerilir.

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

### Kendi kurallarınız

Aynı dosyada `define` ile kural eklenebilir. Önce ad, sonra düzenli ifade yazılır:

```text
define acme-key \bACME-[0-9]{4}-[0-9]{4}\b
define acme-login login=(\S{12,})
```

İfadede grup varsa gizli değer ilk gruptur, yoksa eşleşmenin tamamıdır. Bu kurallar hazır kurallardan önce çalışır.
Ad küçük harf, rakam ve `-` içerebilir. Her satır ayrı tarandığı için ifade satır sonunu aşamaz. Sözdizimi Rust'ın
[regex](https://docs.rs/regex/latest/regex/#syntax) kütüphanesininkidir. En çok 100 kural eklenebilir.

## Nasıl çalışır

1. Dosyalar toplanır. Dizin modunda alt dizinler gezilir, `.git` atlanır, sembolik bağlar izlenmez. Staged
   modunda liste `git diff --cached`, içerik tek bir `git cat-file --batch` sürecinden okunur. Çalışma
   dizinindeki kopyaya bakılmaz. Geçmiş modunda `git rev-list` ve `git diff-tree` çıktısı akış olarak okunur;
   bellekte yalnızca görülen içeriklerin kimlikleri ve bulgular tutulur.
2. İlk 8000 baytında sıfır baytı olan dosyalar ikili sayılıp atlanır. Sınırdan büyük metin dosyaları uyarı
   yazılarak atlanır. Bayt sırası işareti (BOM) olan UTF-16 dosyalar UTF-8'e çevrilir.
3. Her satır aşağıdaki kurallardan geçer. Aynı değer birden çok kurala uyarsa yalnızca en özel kural yazılır.
4. İzin listesi ve taban dosyası uygulanır ve değer maskelenir. 20 bayttan kısa değerler tamamen gizlenir, uzunların yalnızca ilk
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
- `--history` commit iletilerini ve hiçbir dal ya da etiketten erişilemeyen commit'leri taramaz. Sığ klonda (CI
  hizmetlerinde yaygındır) eksik commit'ler taranamaz ve bunun için uyarı yazılır.
- `--history` sonuçta bütün ebeveynlerinden farklı olan birleştirme değişikliklerini de tarar, ama aynı dosyadaki aynı
  değer farklı commit'lerde ya da satırlarda bir kez yazılır.
- `--staged`, değişen satırları değil, eklenmiş dosyanın tamamını tarar. Dosyadaki eski bir değer de bildirilir.
- Dizin modu, `--respect-gitignore` verilmedikçe `.gitignore` dosyasına bakmaz, çünkü `.env` gibi dosyalar genellikle
  oradadır. Bu seçenek git deposu ister ve alt modüllerle iç içe depolara girmez.
- Bilinen bulgunun aynı dosyaya eklenen ikinci kopyası taban dosyasına göre yeni sayılmaz. Taban dosyası her zaman
  verilen yoldan okunur, index'ten okunmaz.
- Parmak izi hesabı bilerek yavaştır. Dört çekirdekli bir makinede 12.600 bulguluk taban dosyası yaklaşık 85 saniyede
  yazıldı.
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
- Sembolik bağlar ve alt modüller hiçbir modda taranmaz.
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
- Bayt sırası işareti olmayan UTF-16 dosyalar sıfır baytı içerdiği için ikili sayılır. Arşivlerin içi açılmaz.
- Dizin, staged ve geçmiş taramasında boyut sınırını aşan dosya uyarı olarak yazılır ama çıkış kodunu değiştirmez.
  Tek dosya ya da standart girdi sınırı aşarsa çıkış kodu 2 olur.
- Yalnızca Unix benzeri sistemler hedeflenir. Linux'ta denendi. macOS'a özgü kod yoktur; kod
  Linux'ta `aarch64-apple-darwin` hedefi için tip kontrolünden geçti, ancak macOS'ta **denenmedi**.

## Geliştirme

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Testlerdeki sahte anahtarlar çalışma anında parçalardan birleştirilir. Testler ağa çıkmaz.
