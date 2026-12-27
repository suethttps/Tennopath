//! Códigos de app autenticador (TOTP, RFC 6238): HMAC-SHA1, 6 dígitos, a cada 30 s.
//! É o formato que Google Authenticator, Microsoft Authenticator, Aegis, 2FAS etc. leem.

use hmac::{Hmac, KeyInit, Mac};
use qrcode::{QrCode, render::svg};
use sha1::Sha1;

/// 160 bits, o tamanho que a RFC 4226 recomenda.
pub const SECRET_BYTES: usize = 20;
const PERIOD: u64 = 30;
const DIGITS: u32 = 6;
/// Aceita o código anterior e o seguinte também, para relógios um pouco fora.
const DRIFT: u64 = 1;

const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

pub fn new_secret() -> [u8; SECRET_BYTES] {
    let mut secret = [0u8; SECRET_BYTES];
    getrandom::fill(&mut secret).expect("gerador de números aleatórios do sistema");
    secret
}

/// Base32 (RFC 4648) sem `=`, como os apps esperam.
pub fn base32(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(5) * 8);
    let (mut buf, mut bits) = (0u32, 0u32);
    for &b in bytes {
        buf = (buf << 8) | b as u32;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(ALPHABET[((buf >> bits) & 31) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(ALPHABET[((buf << (5 - bits)) & 31) as usize] as char);
    }
    out
}

/// Aceita minúsculas, espaços e `=` no fim (do jeito que alguém copiaria).
pub fn from_base32(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 5 / 8);
    let (mut buf, mut bits) = (0u32, 0u32);
    for c in text
        .trim_end_matches('=')
        .chars()
        .filter(|c| !c.is_whitespace())
    {
        let v = ALPHABET
            .iter()
            .position(|&a| a as char == c.to_ascii_uppercase())? as u32;
        buf = (buf << 5) | v;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    Some(out)
}

/// Código de 6 dígitos do intervalo `step` (segundos desde 1970 / 30).
pub fn code(secret: &[u8], step: u64) -> u32 {
    let mut mac =
        Hmac::<Sha1>::new_from_slice(secret).expect("HMAC aceita chave de qualquer tamanho");
    mac.update(&step.to_be_bytes());
    let h = mac.finalize().into_bytes();
    let at = (h[h.len() - 1] & 0x0f) as usize;
    let bin = u32::from_be_bytes([h[at] & 0x7f, h[at + 1], h[at + 2], h[at + 3]]);
    bin % 10u32.pow(DIGITS)
}

pub fn step_at(unix_seconds: u64) -> u64 {
    unix_seconds / PERIOD
}

/// O intervalo em que `typed` vale, perto de `now`. `None` se não vale em nenhum.
pub fn matching_step(secret: &[u8], typed: &str, now: u64) -> Option<u64> {
    let typed = typed.trim().replace(' ', "");
    if typed.len() != DIGITS as usize || !typed.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let typed: u32 = typed.parse().ok()?;
    let current = step_at(now);
    (current.saturating_sub(DRIFT)..=current + DRIFT).find(|&s| code(secret, s) == typed)
}

/// Endereço `otpauth://` que o app lê pelo QR code. SHA1, 6 dígitos e 30 s são o padrão do
/// formato, então ficam de fora: um endereço mais curto vira um QR menos denso, que a câmera
/// do Google Authenticator lê melhor.
pub fn uri(issuer: &str, account: &str, secret: &[u8]) -> String {
    let enc = |s: &str| -> String {
        s.bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                    (b as char).to_string()
                }
                _ => format!("%{b:02X}"),
            })
            .collect()
    };
    format!(
        "otpauth://totp/{}:{}?secret={}&issuer={}",
        enc(issuer),
        enc(account),
        base32(secret),
        enc(issuer)
    )
}

/// QR code em SVG, escuro sobre branco (os leitores precisam do contraste), com cada
/// módulo de 5 px inteiros e a margem de 4 módulos que os leitores esperam.
pub fn qr_svg(text: &str) -> String {
    QrCode::new(text.as_bytes())
        .expect("o endereço cabe num QR code")
        .render::<svg::Color>()
        .module_dimensions(5, 5)
        .dark_color(svg::Color("#000000"))
        .light_color(svg::Color("#ffffff"))
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vetores da RFC 6238 (SHA1), com 6 dígitos.
    #[test]
    fn codigos_da_rfc() {
        let secret = b"12345678901234567890";
        for (t, expected) in [
            (59, 287_082),
            (1_111_111_109, 81_804),
            (1_111_111_111, 50_471),
            (1_234_567_890, 5_924),
            (2_000_000_000, 279_037),
        ] {
            assert_eq!(code(secret, step_at(t)), expected, "t={t}");
        }
    }

    #[test]
    fn aceita_um_intervalo_para_cada_lado() {
        let secret = b"12345678901234567890";
        let now = 1_111_111_109;
        let at = |s: u64| format!("{:06}", code(secret, s));
        let cur = step_at(now);
        assert_eq!(matching_step(secret, &at(cur), now), Some(cur));
        assert_eq!(matching_step(secret, &at(cur - 1), now), Some(cur - 1));
        assert_eq!(matching_step(secret, &at(cur + 1), now), Some(cur + 1));
        assert_eq!(matching_step(secret, &at(cur + 2), now), None);
        assert_eq!(matching_step(secret, "081 804", now), Some(cur));
        for bad in ["", "81804", "0818045", "abcdef", "08180a"] {
            assert_eq!(matching_step(secret, bad, now), None, "{bad}");
        }
    }

    #[test]
    fn base32_ida_e_volta() {
        assert_eq!(
            base32(b"12345678901234567890"),
            "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ"
        );
        assert_eq!(base32(b"f"), "MY");
        assert_eq!(base32(b"foobar"), "MZXW6YTBOI");
        let s = new_secret();
        assert_eq!(from_base32(&base32(&s)).unwrap(), s);
        assert_eq!(from_base32("mzxw 6ytb oi==").unwrap(), b"foobar");
        assert_eq!(from_base32("MZ1"), None);
        assert_ne!(new_secret(), new_secret());
    }

    #[test]
    fn endereco_e_qr() {
        let u = uri("Tennos Path", "tenno_1", b"12345678901234567890");
        assert_eq!(
            u,
            "otpauth://totp/Tennos%20Path:tenno_1?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ\
             &issuer=Tennos%20Path"
        );
        let svg = qr_svg(&u);
        assert!(svg.contains("<svg") && svg.contains("#000000"));
    }
}
