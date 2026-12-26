<div align="center">

<img src="assets/logo/logo.svg" width="112" alt="">

<h1>Sieve Scan</h1>

Kodda, commit edilmek üzere olan dosyalarda ve bütün git geçmişinde unutulmuş parolaları ve anahtarları bulur.

[Web sitesi](https://sieve-scan.nafru.com/) | [İndirme](https://github.com/0furkancolak/sieve-scan/releases/latest) | [Destek](https://github.com/sponsors/nafrucom)

[English](README.md) | Türkçe | [Deutsch](README.de.md)

[![Sürüm](https://img.shields.io/github/v/release/0furkancolak/sieve-scan)](https://github.com/0furkancolak/sieve-scan/releases/latest)
[![CI](https://github.com/0furkancolak/sieve-scan/actions/workflows/ci.yml/badge.svg)](https://github.com/0furkancolak/sieve-scan/actions/workflows/ci.yml)
[![Lisans](https://img.shields.io/badge/Lisans-Apache--2.0-blue)](LICENSE)

</div>

![Sieve Scan değerleri maskelenmiş üç bulgu listeliyor, ardından sızan bir GitHub token'ı için ne yapılacağını açıklıyor](docs/ekran.png)

## Neden

Hızlı bir deneme için API anahtarını koda yazıp unutuyorsunuz. Repo herkese açılınca ya da biri yedeği paylaşınca anahtar da gidiyor. Satırı silmek yetmiyor, çünkü git eski sürümü saklıyor.

Sieve Scan sırrı commit'ten önce yakalar, geçmişte kalanları da bulur. Bildirdiği her değeri maskeler ve hiçbir yere bir şey göndermez. Böylece taramanın kendisi yeni bir sızıntıya dönüşmez.

## Özellikler

- **Değeri hiçbir zaman tam yazmaz.** Bulgu `ghp_****` gibi görünür. 20 bayttan kısa değerler tamamen gizlenir.
- **Nereye bakacağını siz seçersiniz.** Bir dizin, tek dosya, standart girdi, git'e eklenmiş dosyalar, bir dalın eklediği satırlar ya da commit iletileriyle birlikte bütün geçmiş taranabilir.
- **87 tür sır tanır.** Bulut, ödeme, paket ve mesajlaşma hizmetlerinin anahtarları, özel anahtarlar, adreslerdeki parolalar, atanan değerler ve rastgele metin. Şirketinize özel anahtar biçimini de ekleyebilirsiniz.
- **Sonraki adımı söyler.** `sieve-scan explain`, kuralın ne bulduğunu ve sızıntıdan sonra yapılacakları anlatır.
- **Eski projelerde de kullanılabilir.** Taban dosyası bugünkü bulguları nedeni ve son günüyle kabul eder, denetim yalnızca yeni bulgularda başarısız olur.
- **Yanlış alarmlar açıkça yönetilir.** Bir yorum tek satırı susturur, `.sieve-scan-allow` yolları ve kuralları kapsar.
- **İnsanlar ve CI için rapor yazar.** Metin, JSON, SARIF, HTML ve GitHub açıklamaları. `--fail-on high` ile yalnızca ağır bulgular 1 koduyla çıkar.

## Kurulum

**macOS ve Linux**, [Homebrew](https://brew.sh) ile:

```sh
brew install 0furkancolak/tap/sieve-scan
```

**Windows**, [Scoop](https://scoop.sh) ile:

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install sieve-scan
```

**Kurulum dosyaları ve arşivler** [son sürümün sayfasındadır](https://github.com/0furkancolak/sieve-scan/releases/latest):

| Sistem | Dosya |
| --- | --- |
| Windows (x86_64) | `-setup.exe`, yalnızca sizin kullanıcınız için kurar ve programı `PATH` değerine ekler, ya da `.zip` |
| Debian ve Ubuntu (x86_64) | `.deb` |
| Diğer Linux sistemleri (x86_64, glibc 2.35 veya yenisi) | `.tar.gz` |
| macOS (Apple Silicon ve Intel) | `.zip` |

Mac paketi imzalı ve Apple onaylıdır. Windows dosyaları imzasızdır, elle indirdiğiniz dosyayı ilk açışınızda Windows uyarır. İndirdiğiniz dosyanın bozulmadığını aynı sayfadaki `SHA256SUMS` ile denetleyebilirsiniz. git seçenekleri için `git` gerekir.

**Kaynaktan** kurmak için Rust 1.89 veya yenisi gerekir:

```sh
git clone https://github.com/0furkancolak/sieve-scan
cd sieve-scan
cargo install --locked --path .
```

## Hızlı başlangıç

```sh
sieve-scan                             # bulunulan dizini tarar
sieve-scan --staged                    # sonraki commit'e girecekleri tarar
sieve-scan --diff origin/main          # dalınızın eklediği satırları tarar
sieve-scan --history                   # bütün dal ve etiketlerin her commit'ini tarar
sieve-scan explain github-token        # kuralın ne bulduğu ve sızıntıdan sonra ne yapılacağı
```

Çıkış kodu bir şey bulunmazsa 0, bulgu varsa 1, taranamayan bir şey varsa 2 olur.

Her commit'i denetlemek için `.git/hooks/pre-commit` dosyasını şu içerikle oluşturup `chmod +x .git/hooks/pre-commit` ile çalıştırılabilir yapabilirsiniz:

```sh
#!/bin/sh
exec sieve-scan --staged
```

Zaten bulguları olan bir projede bunları bir kez kabul edip sonrasında yalnızca yenileri bildirtebilirsiniz:

```sh
sieve-scan --write-baseline .sieve-scan-baseline
sieve-scan --baseline .sieve-scan-baseline
```

## Sınırlar

- **Her sırrı bulmaz.** Kurallar kalıp arar, bu yüzden bir değeri kaçırabilir ya da zararsız metni bildirebilir. Birden çok satıra bölünmüş değerler birleştirilmez.
- **Geçmişteki anahtar sızmış sayılmalıdır.** Dosya çoktan silinmiş olsa da anahtarın ilgili hizmette iptal edilmesi gerekir. Sieve Scan bir anahtarın hâlâ çalışıp çalışmadığını denemez.
- **Taban dosyası kısa parolaları tam korumaz.** Değerin yerine tuzlanmış bir Argon2id parmak izi saklanır, ama dosyayı ele geçiren biri yaygın parolaları tek tek deneyebilir. Rastgele üretilmiş anahtarlar için bu risk yoktur.
- Hizmet biçimleri belgelere, bilinen örneklere ve Gitleaks kurallarına göre yazıldı ve uydurma değerlerle denendi, gerçek anahtarlarla denenmedi.
- CI'da yaygın olan sığ klonda eski commit'ler yoktur. `--history` bunu uyarıyla bildirir, `--diff` çalışmayabilir.
- 5 MiB'tan büyük dosyalar uyarıyla atlanır, `--max-size` bu sınırı değiştirir. Arşivler yalnızca `--archives` ile açılır.
- **Windows'ta henüz elle kullanılmadı.** Testler orada GitHub'ın Windows Server 2022 makinesinde koşar. Mac paketinin Intel bölümü Rosetta ile denendi, gerçek bir Intel Mac'te denenmedi.

Her kural türünün neyi dışarıda bıraktığı [tam listededir](docs/usage.tr.md#sınırlar).

## Belgeler

- [Kullanım kılavuzu](docs/usage.tr.md): bütün komut ve seçenekler, önem dereceleri, taban dosyası, izin listesi, kendi kurallarınız, hazır kuralların tamamı ve sınırların tam listesi.
- [Değişiklikler](CHANGELOG.md) (İngilizce)
- [Güvenlik](SECURITY.md) (İngilizce)

## Katkı

Hataları ve önerilerinizi [issue](https://github.com/0furkancolak/sieve-scan/issues) olarak yazabilirsiniz. Değişiklik göndermeden önce `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` ve `cargo test --locked` komutlarının temiz geçmesi beklenir. Güvenlik sorunları herkese açık bir issue olarak yazılmamalıdır, nasıl özel olarak bildirileceği [SECURITY.md](SECURITY.md) dosyasındadır.

## Destek

Sieve Scan ücretsizdir. İşinize yarıyorsa [GitHub Sponsors](https://github.com/sponsors/nafrucom) üzerinden destek olabilirsiniz, olmasanız da bütün özellikler ücretsiz kalır.

## Lisans

[Apache-2.0](LICENSE). Bazı hizmet kurallarının kalıpları [Gitleaks](https://github.com/gitleaks/gitleaks) (MIT) projesinden uyarlandı. Programın içindeki kütüphanelerin lisansları [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt) dosyasındadır.

Geliştiren: [Nafru](https://nafru.com). Diğer konular için [iletişim sayfasını](https://nafru.com/tr/iletisim) kullanabilirsiniz.
