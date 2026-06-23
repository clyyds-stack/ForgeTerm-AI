use std::path::PathBuf;

use crate::config::ProviderConfig;
use crate::error::{AiEngineError, AiEngineResult};
use crate::models::LocalOperationsMemory;

pub struct AiStore {
    data_dir: PathBuf,
}

impl AiStore {
    pub fn new(data_dir: PathBuf) -> Self {
        Self { data_dir }
    }

    pub fn load_provider_config(&self) -> AiEngineResult<ProviderConfig> {
        match std::fs::read_to_string(self.settings_path()) {
            Ok(json) => {
                serde_json::from_str(&json).map_err(|error| AiEngineError::Store(error.to_string()))
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                Ok(ProviderConfig::default())
            }
            Err(error) => Err(AiEngineError::Store(error.to_string())),
        }
    }

    pub fn save_provider_config(&self, config: &ProviderConfig) -> AiEngineResult<()> {
        let json = serde_json::to_string_pretty(config)
            .map_err(|error| AiEngineError::Store(error.to_string()))?;
        self.write_file(self.settings_path(), json)
    }

    pub fn load_memory(&self) -> AiEngineResult<LocalOperationsMemory> {
        match std::fs::read_to_string(self.memory_path()) {
            Ok(json) => {
                serde_json::from_str(&json).map_err(|error| AiEngineError::Store(error.to_string()))
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                Ok(LocalOperationsMemory::default())
            }
            Err(error) => Err(AiEngineError::Store(error.to_string())),
        }
    }

    pub fn save_memory(&self, memory: &LocalOperationsMemory) -> AiEngineResult<()> {
        let json = serde_json::to_string_pretty(memory)
            .map_err(|error| AiEngineError::Store(error.to_string()))?;
        self.write_file(self.memory_path(), json)
    }

    pub fn decrypt_config_api_key(
        &self,
        config: &ProviderConfig,
    ) -> AiEngineResult<Option<String>> {
        config
            .api_key_encrypted
            .as_deref()
            .map(|encrypted| self.unprotect_secret(encrypted))
            .transpose()
    }

    pub fn protect_secret(&self, secret: &str) -> AiEngineResult<String> {
        protect_secret(secret).map_err(AiEngineError::Store)
    }

    pub fn unprotect_secret(&self, encrypted: &str) -> AiEngineResult<String> {
        unprotect_secret(encrypted).map_err(AiEngineError::Store)
    }

    pub fn settings_path(&self) -> PathBuf {
        self.data_dir.join("ai-settings.json")
    }

    pub fn memory_path(&self) -> PathBuf {
        self.data_dir.join("local-operations-memory.json")
    }

    fn write_file(&self, path: PathBuf, content: String) -> AiEngineResult<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| AiEngineError::Store(error.to_string()))?;
        }
        std::fs::write(path, content).map_err(|error| AiEngineError::Store(error.to_string()))
    }
}

#[cfg(target_os = "windows")]
fn protect_secret(secret: &str) -> Result<String, String> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let input = CRYPT_INTEGER_BLOB {
        cbData: secret.len() as u32,
        pbData: secret.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    let ok = unsafe {
        CryptProtectData(
            &input,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok == 0 {
        return Err("Windows DPAPI encryption failed".to_string());
    }
    let bytes = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) };
    let encoded = hex_encode(bytes);
    unsafe {
        LocalFree(output.pbData as *mut std::ffi::c_void);
    }
    Ok(encoded)
}

#[cfg(target_os = "windows")]
fn unprotect_secret(encoded: &str) -> Result<String, String> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let mut bytes = hex_decode(encoded)?;
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_mut_ptr(),
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    let ok = unsafe {
        CryptUnprotectData(
            &input,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok == 0 {
        return Err("Windows DPAPI decryption failed".to_string());
    }
    let bytes = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) };
    let secret = String::from_utf8(bytes.to_vec()).map_err(|error| error.to_string());
    unsafe {
        LocalFree(output.pbData as *mut std::ffi::c_void);
    }
    secret
}

#[cfg(not(target_os = "windows"))]
fn protect_secret(secret: &str) -> Result<String, String> {
    Ok(hex_encode(secret.as_bytes()))
}

#[cfg(not(target_os = "windows"))]
fn unprotect_secret(encoded: &str) -> Result<String, String> {
    String::from_utf8(hex_decode(encoded)?).map_err(|error| error.to_string())
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        encoded.push(HEX[(byte >> 4) as usize] as char);
        encoded.push(HEX[(byte & 0x0f) as usize] as char);
    }
    encoded
}

fn hex_decode(value: &str) -> Result<Vec<u8>, String> {
    if !value.len().is_multiple_of(2) {
        return Err("Encrypted value has invalid hex length".to_string());
    }
    let mut bytes = Vec::with_capacity(value.len() / 2);
    for pair in value.as_bytes().chunks_exact(2) {
        let high = hex_value(pair[0])?;
        let low = hex_value(pair[1])?;
        bytes.push((high << 4) | low);
    }
    Ok(bytes)
}

fn hex_value(value: u8) -> Result<u8, String> {
    match value {
        b'0'..=b'9' => Ok(value - b'0'),
        b'a'..=b'f' => Ok(value - b'a' + 10),
        b'A'..=b'F' => Ok(value - b'A' + 10),
        _ => Err("Encrypted value contains non-hex data".to_string()),
    }
}
