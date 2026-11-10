//! Cifrado de `launcher-data.json`, compatible con el de la versión Electron.
//!
//! Electron usa `electron-store` 8.2.0, que delega en `conf` 10.2.0:
//!
//! - Archivo = IV (16 bytes al azar) + `:` + texto cifrado.
//! - Cifrado AES-256-CBC con relleno PKCS#7.
//! - Clave = PBKDF2-HMAC-SHA512(contraseña, sal, 10 000 vueltas, 32 bytes).
//! - Contraseña = contenido de `key.txt`, tal cual (64 dígitos hexadecimales).
//! - Sal = `iv.toString()`: el IV interpretado como texto UTF-8, con cada
//!   secuencia inválida reemplazada por U+FFFD. Es una rareza de `conf` 10
//!   y hay que reproducirla exacta; `String::from_utf8_lossy` hace el mismo
//!   reemplazo (comprobado contra Node en las pruebas de este módulo).
//!
//! Las versiones nuevas de `conf` usan el IV en bruto como sal. Al leer se
//! aceptan los dos esquemas; al escribir se usa siempre el de `conf` 10, que
//! es el único que entiende el launcher Electron publicado (por si un
//! jugador vuelve a la versión anterior).

use aes::cipher::block_padding::Pkcs7;
use aes::cipher::{BlockModeDecrypt, BlockModeEncrypt, KeyIvInit};
use pbkdf2::pbkdf2_hmac;
use sha2::Sha512;

type Encryptor = cbc::Encryptor<aes::Aes256>;
type Decryptor = cbc::Decryptor<aes::Aes256>;

const IV_LEN: usize = 16;
const ROUNDS: u32 = 10_000;

fn derive_key(password: &str, salt: &[u8]) -> [u8; 32] {
    let mut key = [0u8; 32];
    pbkdf2_hmac::<Sha512>(password.as_bytes(), salt, ROUNDS, &mut key);
    key
}

/// Sal del esquema de `conf` 10: `iv.toString()` de Node.
fn legacy_salt(iv: &[u8]) -> Vec<u8> {
    String::from_utf8_lossy(iv).into_owned().into_bytes()
}

fn decrypt_with(key: &[u8; 32], iv: &[u8], ciphertext: &[u8]) -> Option<Vec<u8>> {
    Decryptor::new_from_slices(key, iv).ok()?.decrypt_padded_vec::<Pkcs7>(ciphertext).ok()
}

/// Cifra con un IV dado (el llamador debe pasar uno al azar por cada escritura).
pub fn encrypt(password: &str, iv: [u8; IV_LEN], plaintext: &[u8]) -> Vec<u8> {
    let key = derive_key(password, &legacy_salt(&iv));
    let ciphertext = Encryptor::new_from_slices(&key, &iv)
        .expect("clave e IV de tamaño fijo")
        .encrypt_padded_vec::<Pkcs7>(plaintext);
    let mut out = Vec::with_capacity(IV_LEN + 1 + ciphertext.len());
    out.extend_from_slice(&iv);
    out.push(b':');
    out.extend_from_slice(&ciphertext);
    out
}

/// Descifra un archivo escrito por `conf` (esquema antiguo o nuevo).
/// `None` si el contenido no tiene ese formato o la clave no corresponde.
/// Solo se da por bueno un resultado que sea texto UTF-8.
pub fn decrypt(password: &str, data: &[u8]) -> Option<Vec<u8>> {
    if data.len() <= IV_LEN + 1 || data[IV_LEN] != b':' {
        return None;
    }
    let (iv, ciphertext) = (&data[..IV_LEN], &data[IV_LEN + 1..]);
    [legacy_salt(iv), iv.to_vec()]
        .iter()
        .filter_map(|salt| decrypt_with(&derive_key(password, salt), iv, ciphertext))
        .find(|plain| std::str::from_utf8(plain).is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(text: &str) -> Vec<u8> {
        (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap()).collect()
    }

    /// Vectores generados con Node (`tools/cifrado/vectores.mjs`): para cada
    /// IV, los bytes de `Buffer.from(iv.toString())`.
    #[test]
    fn la_sal_coincide_con_iv_to_string_de_node() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!("../tests/fixtures/sales.json")).unwrap();
        let cases = fixture.as_array().unwrap();
        assert!(cases.len() >= 200);
        for case in cases {
            let iv = hex(case["iv"].as_str().unwrap());
            assert_eq!(legacy_salt(&iv), hex(case["sal"].as_str().unwrap()), "iv {}", case["iv"]);
        }
    }

    /// Archivos cifrados por `conf` 10.2.0 (la librería real de Electron).
    #[test]
    fn descifra_lo_que_escribe_conf() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!("../tests/fixtures/cifrados.json")).unwrap();
        let password = fixture["clave"].as_str().unwrap();
        for case in fixture["casos"].as_array().unwrap() {
            let plain = decrypt(password, &hex(case["archivo"].as_str().unwrap())).expect("debe descifrar");
            assert_eq!(String::from_utf8(plain).unwrap(), case["texto"].as_str().unwrap());
        }
    }

    #[test]
    fn ida_y_vuelta() {
        let password = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
        let text = "{\n\t\"accounts\": [],\n\t\"ñ\": \"áé\"\n}";
        // Un IV con bytes que no son UTF-8 válido: el caso delicado de la sal.
        let iv = [0xff, 0xfe, 0x80, 0x41, 0xc3, 0x28, 0xe2, 0x82, 0x00, 0x7f, 0xf0, 0x9f, 0x98, 0x10, 0xed, 0xa0];
        let file = encrypt(password, iv, text.as_bytes());
        assert_eq!(&file[..16], &iv);
        assert_eq!(file[16], b':');
        assert_eq!(decrypt(password, &file).unwrap(), text.as_bytes());
    }

    #[test]
    fn clave_incorrecta_o_texto_plano_no_descifran() {
        let file = encrypt("clave-buena", [7u8; 16], b"{\"a\":1}");
        assert!(decrypt("clave-mala", &file).is_none());
        assert!(decrypt("clave-buena", b"{\n\t\"accounts\": []\n}").is_none());
        assert!(decrypt("clave-buena", b"").is_none());
    }
}
